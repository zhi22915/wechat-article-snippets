# RustFS 里的 fsync 与 fdatasync，一份被写进源码的持久化实战指南

对象存储有一个绕不开的问题。客户端收到 200 OK 的那一刻，数据到底算不算真的落盘了？

断电、内核崩溃、磁盘掉线，任何一种发生在这个瞬间，已确认的写入会不会凭空消失？这个问题在 RustFS 里被拆成了五个档位，从完全同步到彻底放开。更有意思的是，这套分档不只是一份运维文档，它把每一步取舍都写进了源码。

这篇把官方的 `docs/operations/durability-modes.md` 和 `ecstore` 的实际实现放在一起讲。看完你会明白每个档位在内核层面到底做了什么，掉电后究竟会丢什么，以及 RustFS 用了哪些手段把 fsync 的开销压下去。

## 先分清两个系统调用

`fsync` 和 `fdatasync` 经常被混着说，RustFS 对它们的用法有明确分工。

Rust 标准库里，`File::sync_all()` 对应 `fsync`，`File::sync_data()` 对应 `fdatasync`。两者的差别在元数据。

`fsync` 保证文件的数据和全部元数据都写到设备，包括 size、mtime、ctime 这些属性。`fdatasync` 只保证数据，以及检索这份数据所必需的元数据，比如文件长度。它跳过那些不影响读取的元数据更新，因此通常能少一次或几次设备写。

RustFS 的原则很直接。文件内容用 `fdatasync`，目录条目用 `fsync`。

看 `ecstore/src/disk/os.rs` 里的文件同步函数：

```rust
pub(crate) fn sync_file(path: &Path) -> io::Result<()> {
    #[cfg(test)]
    let _probe = file_sync_probe::enter(path);
    #[cfg(windows)]
    let file = std::fs::OpenOptions::new().write(true).open(path)?;
    #[cfg(not(windows))]
    let file = std::fs::File::open(path)?;
    file.sync_data()          // fdatasync，只刷数据
}
```

目录同步走的是另一条路：

```rust
pub(crate) fn fsync_dir_std(dir: impl AsRef<Path>) -> io::Result<()> {
    fsync_directory_handle_std(dir.as_ref(), None)
}

pub(crate) fn fsync_directory_handle_std(dir: &Path, opened: Option<&std::fs::File>) -> io::Result<()> {
    // ...
    match opened {
        Some(file) => file.sync_all()?,                    // fsync，刷目录条目
        None => std::fs::File::open(dir)?.sync_all()?,
    }
}
```

为什么目录必须 `fsync`。因为 `rename` 只是改了内存里的目录项，掉电后这个改动可能丢失。文件数据刷下去了，但指向它的名字没了，对象照样不存在。这是很多人第一次写持久化代码时踩的坑。

## 提交点的铁律：fdatasync 到 rename 再到 fsync 目录

RustFS 把一次落盘的完整顺序写成了注释，放在 `local.rs` 的 I/O 后端定义里：

```rust
/// Commit-point durability
/// (fdatasync -> rename -> fsync-dir in `rename_data`) is deliberately NOT
/// part of this trait.
```

这段话有两层意思。第一层是顺序，数据先 `fdatasync`，然后 `rename` 到最终路径，最后对父目录 `fsync`。第二层是边界，这个提交点刻意不放在 `LocalIoBackend` trait 里，因为它属于磁盘层的持久化语义，不该被可替换的 I/O 后端实现稀释。

顺序本身不能错。数据没刷就 `rename`，掉电后可能留下一个空壳文件。改了名字不刷目录，掉电后名字回滚，新写入的对象直接消失。

RustFS 的测试里有一批断言专门守这条不变量，比如：

```rust
"tmp parent dir must not be fsynced for a write-then-rename tmp file"
"destination parent dir must be fsynced after the commit rename"
```

第一个断言说明，临时文件所在目录不用刷，因为临时名字会被 `rename` 抹掉，刷它是白做功。第二个断言说明，提交之后的目标目录必须刷。官方在这点上算得很细，小对象同步预算表里专门解释了为什么要保留祖先目录的屏障。

## 五个档位到底差在哪

`RUSTFS_DURABILITY_MODE` 有四个值，`strict`、`file-sync`、`relaxed`、`none`，加上一个只能由旧开关触发的 `legacy-off`。默认值是 `strict`。

先看官方给出的写入点矩阵。这张表是理解全部差异的钥匙：

| 写入点 | strict | file-sync | relaxed | none | legacy-off |
| --- | --- | --- | --- | --- | --- |
| 纠删分片文件，提交 rename 前 fdatasync | 是 | 是 | 是 | 否 | 否 |
| 分片上传 part，rename_part 前 fdatasync | 是 | 是 | 是 | 否 | 否 |
| xl.meta 内容，提交 rename 前的临时写入 | 是 | 是 | 否 | 否 | 否 |
| 内联对象，数据嵌在 xl.meta 里 | 是 | 是 | 否 | 否 | 否 |
| 恢复日志、见证者、回滚状态 | 是 | 是 | 否 | 否 | 否 |
| 普通提交和新祖先目录条目 | 是 | 否 | 否 | 否 | 否 |
| 系统关键写入 | 是 | 是，锁定 | 是，锁定 | 是，锁定 | 否 |

表格读下来，规律就清楚了。

`strict` 全开。每个被确认的写入，在返回 200 OK 之前，payload、xl.meta、回滚备份、目录条目全部刷盘。整节点掉电不丢已确认数据，这是 RustFS 一直以来的主线行为。

`file-sync` 保住文件内容，放开目录条目。分片数据和最终 xl.meta 会同步，但普通的提交 rename 和新目录条目不单独刷。掉电后 inode 内容还在，可是一个刚确认的新对象名可能消失，一次覆盖可能回退到旧版本。这一档更接近 MinIO 默认的对象路径边界。

`relaxed` 只保 payload。非内联对象的数据会 `fdatasync`，但 xl.meta 和目录条目全部留给页缓存。代价很重，官方的措辞是诚实到有点吓人：

> 在这块盘上，一个刚被确认的版本可能整个丢失，而不只是目录项回滚。当 xl.meta 字节和 rename 的目录项都没同步时，提交本身就会消失，幸存的分片字节变成无人引用的孤儿。

内联小对象在这一档最危险。它们的数据就住在 xl.meta 里，xl.meta 不同步，等于每个小对象都没有任何一次同步。文档里明确写，小对象在 relaxed 下丢失窗口最大。

`none` 对对象数据路径彻底不刷。`legacy-off` 更狠，连系统关键元数据也不刷，包括 `format.json`。官方建议用 `none` 代替它。

## 系统关键写入永远锁定在 strict

这里有个容易被忽略的设计。写入 `.rustfs.sys` 和 `.minio.sys` 的操作，无论当前档位是什么，都强制走 `strict`：

- `format.json`、IAM 配置、集群配置、桶元数据
- MinIO 迁移过程中的同名命名空间

例外只有 `legacy-off`。

暂存区是个巧妙的边界。`.rustfs.sys/tmp` 和 `.rustfs.sys/multipart` 里放的是用户对象数据，它们跟随配置的档位。但 durability 由提交时的目标卷决定，所以一个暂存在 tmp 里的 IAM 对象，最终仍按 `strict` 提交。

这个设计让宽松档位只作用于用户数据，系统自身的命脉始终保住。durability 是服务端配置，任何请求头都调不高也调不高。

## 每桶覆盖怎么做到的

全局档位之外，单个桶可以有自己的档位。覆盖存在桶元数据里，是一个 `durability.json` 条目，路径为 `.rustfs.sys/buckets/<bucket>/.metadata.bin`，作为 RustFS 扩展字段写入，MinIO 的解码器会跳过它。

配置通过管理 API 完成：

```bash
# 设置覆盖
curl -X PUT "http://<host>/rustfs/admin/v3/bucket-durability/<bucket>" \
     -d '{"mode":"file-sync"}'

# 读回，mode 为 null 表示继承全局
curl "http://<host>/rustfs/admin/v3/bucket-durability/<bucket>"

# 清除覆盖，恢复继承
curl -X DELETE "http://<host>/rustfs/admin/v3/bucket-durability/<bucket>"
```

覆盖在提交点按写解析，不需要重启。解析顺序是：系统关键命名空间恒为 `strict`，桶有覆盖则桶覆盖胜出，否则用全局档位。桶覆盖在两个方向都生效，全局 strict 下某个桶可以 relaxed，全局 relaxed 下某个桶也能锁回 strict。

滚动升级时有个陷阱值得单独说。官方特意警告，在所有节点都升级到认识新值的版本之前，不要设置进程级的 `file-sync`。老节点会把这个值当无效值，回退到旧开关。稳妥做法是用 fail-closed 的桶覆盖，并让 `RUSTFS_NEW_BUCKET_DURABILITY_MODE` 保持 `inherit`，等全集群升级完再动。

`file-sync` 的桶覆盖用了向后兼容的 fail-closed 编码。存进 JSON 的是 `mode: strict` 加一个 `file_sync` 标记。认识标记的节点应用 `file-sync`，不认识的老节点忽略标记，应用更强的 `strict`。降级方向永远安全。

## 环境变量一览

把散落在源码和文档里的开关整理到一起：

| 变量 | 作用 | 默认值 |
| --- | --- | --- |
| `RUSTFS_DURABILITY_MODE` | 全局档位 | `strict` |
| `RUSTFS_DRIVE_SYNC_ENABLE` | 旧版二元开关，被上面覆盖 | `true` |
| `RUSTFS_NEW_BUCKET_DURABILITY_MODE` | 新桶继承的档位 | `inherit` |
| `RUSTFS_RUNTIME_FSYNC_BLOCKING_THREADS` | 专用 fsync 线程池大小 | `64` |
| `RUSTFS_EXPERIMENTAL_FILE_FDATASYNC_GROUP_COMMIT_ENABLE` | 文件 fdatasync 组提交 | `false` |
| `RUSTFS_EXPERIMENTAL_DST_DIR_FSYNC_GROUP_COMMIT_ENABLE` | 目标目录 fsync 组提交 | `false` |
| `RUSTFS_EXPERIMENTAL_FILE_FDATASYNC_GROUP_COMMIT_WAIT_MICROS` | 组提交攒批等待，上限 1000 微秒 | `0` |
| `RUSTFS_OBJECT_DIRECT_IO_WRITE_ENABLE` | Linux 对象直写 | `false` |

档位解析一次然后缓存。老实现每次 PUT 要调十几次 `getenv`，新实现直接从内存读。改环境变量需要重启进程，启动时会在 `disk_local_durability_mode` 事件里记录解析结果。

## 性能优化一：给 fsync 单独开一个线程池

fsync 有个特性，它会让线程阻塞在设备上，而且阻塞时间不受控。如果它和 pread、stat、open 这些操作共用一个线程池，一批慢 fsync 就能把读请求全部饿死。

RustFS 的解法是给 fsync 建独立的 runtime：

```rust
static FSYNC_RUNTIME: LazyLock<Option<tokio::runtime::Runtime>> = LazyLock::new(|| {
    let threads = rustfs_utils::get_env_usize(
        rustfs_config::ENV_FSYNC_BLOCKING_THREADS,
        rustfs_config::DEFAULT_FSYNC_BLOCKING_THREADS,
    );
    if threads <= 1 {
        return None;    // 退化为使用主 runtime，行为零变化
    }
    let workers = crate::runtime::detect_worker_parallelism().get().min(8);
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    builder
        .worker_threads(workers)
        .max_blocking_threads(threads)
        .thread_name("rustfs-fsync")
        .thread_stack_size(512 * 1024)
        .enable_all();
    // ...
});
```

注释把意图写得很清楚：线程数大于 1 时才隔离设备绑定型 fsync，让读操作不被饿死；不配置就退回主 runtime，行为零变化。这是一个克制的默认值设计，隔离是可选增强，不是强制改造。

还有个线程局部标记 `FSYNC_ON_CURRENT_RUNTIME`。属于隔离 I/O runtime 的线程会置上它，之后这些线程的 fsync 用自己 runtime 的阻塞预算，不跨池借线程。

并发量也要控。`default_global_file_sync_limit` 按 CPU 核数缩放，再夹在 64 到 512 之间，最后还要受阻塞线程数一半的约束：

```rust
fn default_global_file_sync_limit(cpu_count: usize, max_blocking_threads: usize) -> usize {
    let cpu_scaled = cpu_count
        .max(1)
        .saturating_mul(MAX_PARALLEL_FILE_SYNCS)      // 16
        .clamp(MIN_GLOBAL_FILE_SYNCS, MAX_GLOBAL_FILE_SYNCS);  // 64..512
    cpu_scaled.min((max_blocking_threads.max(1) / 2).max(1))
}
```

每块盘还有独立的 semaphore，上限 `MAX_PARALLEL_FILE_SYNCS`，也就是 16。全局和每盘两级限流，避免一台机器上的几十块盘同时把设备打满。

## 性能优化二：组提交把多次 fsync 合并成一次

真正的性能大头在组提交。

高并发 PUT 里，很多请求几乎同时走到提交点。如果每个请求各刷一次盘，设备就被迫处理几十次同步写。组提交的思路是把这批请求攒起来，用一次物理 fsync 覆盖全部文件，再把结果广播给每个等待者。

RustFS 实现了两组组提交，都默认关闭，属于实验特性。

**目标目录 fsync 组提交。** 按规范化路径分组，key 里还带上 `isolated` 标志，保证批次和生产者处在同一资源类别。worker 的逻辑是一个 drain 循环：

```rust
let mut batch: Vec<DstDirFsyncWaiter> = {
    let mut group_state = group.inner.lock();
    group_state.pending.drain(..).collect()
};
// ... 一次 dir_file.sync_all() ...
for waiter in batch {
    let _ = waiter.result_tx.send(result.clone());
}
```

锁顺序被明确规定写在注释里：先拿 registry 锁，再拿 per-group 锁，任何路径不许持着 group 锁去申请 registry 锁。这是防死锁的关键约定。

取消语义也处理得很细。`DstDirFsyncWorkerGuard` 的 `Drop` 会在批次被取消时释放所有排队的 owner，但已经发出去的物理批次继续持有自己的 owner，直到系统调用返回。这样既不会泄漏租约，也不会让一次真实落盘的证明提前失效。

**文件 fdatasync 组提交。** 分组 key 是磁盘 semaphore 的指针加 `isolated` 标志。它用 `Slab` 存等待者，每个等待者带一组文件。worker 会先按配置攒批等待，再把所有文件塞进同一个阻塞任务：

```rust
let result = if let Some(disk_permits) = group.disk_permits.upgrade() {
    run_file_sync_blocking(disk_permits, move || {
        for (files, _resource_unit, result) in &mut batch_files {
            match sync_files(files) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
                request_result => *result = request_result,
            }
        }
        Ok(batch_files)
    })
    .await
} else {
    Err(io::Error::other("file fdatasync group commit limiter dropped"))
};
```

这里有个细节值得学。某个文件不存在是请求级错误，只影响那一个 waiter，不该拖垮整批。其他错误才触发 fail-fast。

组提交还带了一整套可观测性埋点，区分 leader 和 follower、记录等待时长、批次大小、在途 waiter 数。毕竟这种优化如果出问题，表现只是延迟曲线异常，没有埋点根本查不出来。

## 性能优化三：让热 worker 留在原地

源码里有一段注释解释了为什么 fsync worker 要在用户态短暂自旋：

```rust
// Keep warm draining workers per disk/lane and spin briefly in user space
// before exiting `spawn_blocking` so back-to-back stages of `PUT` and `DELETE`
// on the same drive do not thrash Tokio's `BlockingPool` (`futex_wake`/`futex_wait`),
// while allowing concurrent fsync callers to enter the kernel simultaneously and
// coalesce in the filesystem journal (`jbd2`/`xfs` group commit).
```

连着两笔 PUT 和 DELETE 落到同一块盘时，worker 反复退出重建会让 Tokio 阻塞池陷入 futex 唤醒与等待的抖动。让 worker 空闲时自旋一小会儿，既避免了抖动，也让并发的 fsync 能同时进入内核，在文件系统的 journal 层自然合并。每盘 fsync 车道上限是 8 个 worker，自旋轮数默认 256，都可以通过 `RUSTFS_EXPERIMENTAL_` 开头的变量调。

这里体现了一个朴素但重要的认识：应用层的组提交和文件系统层的组提交是两层。 ext4 的 jbd2、xfs 的日志都有自己的合并窗口，把并发调用同时送进去，等于借力打力。

## 如何验证自己的部署

官方给了一组可复现的测量方法。在 Linux 上用 `strace` 抓系统调用，配合 `iostat` 看设备：

```bash
strace -f -c -p <pid> -e trace=openat,openat2,close,newfstatat,fstat,statx,getdents64,\
mkdir,mkdirat,rmdir,rename,renameat,renameat2,unlink,unlinkat,read,pread64,\
write,pwrite64,fsync,fdatasync

iostat -x 1
```

几个前提要守住。追踪本身有开销，且会混入其他服务活动，所以要留一次不追踪的基线做延迟和吞吐对比。测量时要记录服务器版本、生效的桶档位、存储类别配置、对象大小分布、键深度、版本控制状态、并发度、文件系统和设备映射。前台和后台区间分开采，scanner 和 heal 的状态要显式说明。

应用层的同步次数和设备 IOPS 是两个层级的东西。文件系统日志、页缓存命中、回写、请求合并都会改变物理操作数量。把 `strace` 数出来的调用次数直接当成设备写次数，是很常见的误判。

## 选型建议

把结论压缩成几条可执行的判断。

**默认留在 strict。** 它是唯一提供完整单盘已确认写入保证的档位。除非有明确的延迟压力和可接受的丢失窗口，不要动。

**file-sync 适合能接受命名空间回退的场景。** 文件内容必须保住，但一个刚确认的新名字消失、一次覆盖回退到旧版本可以接受。它比 relaxed 稳得多，尤其对内联小对象。

**relaxed 只用于多节点且电源域独立的环境。** 所有节点可能同时断电的部署一律不用。单节点必须 strict。这条是官方明文规则，不是建议。

**none 和 legacy-off 只用于丢弃型数据。** 前者保系统配置，后者连 `format.json` 都不保。压测可以，生产不行。

**滚动升级期用桶级覆盖，别动全局。** fail-closed 编码保证老节点读到更强的 strict，等全集群升级完再调整。

**组提交先当实验特性看。** 两项都默认关闭，开启前要在目标硬件上压测，并把 leader/follower 等待指标接进监控。

回到开头那个问题。200 OK 到底算不算落盘，RustFS 的答案是把它变成一个显式选择。选择的前提，是知道每个档位在内核里究竟做了什么，掉电后究竟会丢什么。这份指南的价值就在这里，它没有把取舍藏起来，而是把取舍写进了文档、写进了代码，也写进了测试断言。
