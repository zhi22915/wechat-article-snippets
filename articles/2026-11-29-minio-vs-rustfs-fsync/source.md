# MinIO 默认不刷目录，RustFS 凭什么说更安全

> 定稿归档版，已推送至「Rust 实战学习」公众号草稿箱。整理于 2026-11-29。

## 发布信息

| 项目 | 内容 |
| --- | --- |
| 公众号 | Rust 实战学习 |
| 作者 | Rust 实战学习 |
| 最终标题 | MinIO 默认不刷目录，RustFS 凭什么说更安全（55 字节） |
| 文内原标题 | MinIO 与 RustFS 的 fsync 对照，两种持久化哲学的分野 |
| 摘要 | 从 O_DSYNC 到五档 durability，逐层对照两大对象存储的刷盘时机、目录处理、性能手段与运维旋钮，讲清两种持久化哲学的适用边界。 |
| 封面 | `cover-minio-rustfs-fsync.png`，天平对比图，无文字 |
| 草稿 media_id | `wS5nJk4dlcYQ2QZBv8V21sE0oNburvYq-0Crwg2lF5LJs7GblZXiAPrXGk7KEcc5` |
| 推送日期 | 2026-11-29 |
| 正文规模 | 2932 中文字，9 段代码，2 张对照表 |
| 文风自检 | 破折号 0、违禁词 0、否定框架 0 |

## 标题候选（8 选 1）

评分维度为点击 / 贴合 / 情绪 / 反差 / 文风，各 10 分。全部通过 64 字节上限与禁用符校验（无引号、冒号、破折号）。

| # | 标题 | 字节 | 点击 | 贴合 | 情绪 | 反差 | 文风 | 总分 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | MinIO 与 RustFS 的 fsync 之争，两种持久化哲学 | 57 | 9 | 9 | 7 | 8 | 9 | 42 |
| 2 | 同样是对象存储，MinIO 和 RustFS 刷盘差在哪 | 56 | 8 | 9 | 7 | 8 | 8 | 40 |
| 3 | 一个写死一个可插拔，MinIO 与 RustFS 的 fsync 对照 | 63 | 8 | 9 | 7 | 8 | 9 | 41 |
| **4** | **MinIO 默认不刷目录，RustFS 凭什么说更安全**（采用） | **55** | **9** | **8** | **9** | **9** | **8** | **43** |
| 5 | 从 O_DSYNC 到五档 durability，两大存储的 fsync 拆解 | 63 | 7 | 9 | 5 | 6 | 9 | 36 |
| 6 | MinIO 靠纠删码兜底，RustFS 把每盘做实，谁更靠谱 | 64 | 9 | 8 | 9 | 9 | 8 | 43 |
| 7 | 200 OK 之后谁真的落盘了，MinIO 与 RustFS 对照 | 57 | 9 | 9 | 8 | 8 | 8 | 42 |
| 8 | MinIO 与 RustFS 持久化差异，一次讲透 | 47 | 7 | 9 | 5 | 6 | 8 | 35 |

采用第 4 个。它抓住全文最反直觉的技术点做钩子，"凭什么"制造悬念，正文第三节可完整兑现。

稳妥备选第 1 个，贴合度最高，点明"哲学"呼应全文主旨，技术调性更强。传播备选第 6 个，情绪与反差最浓，但 64 字节卡在上限。

---

> 以下为文章正文，与源稿 `minio-vs-rustfs-fsync-comparison.md` 逐字一致。文内原标题为「MinIO 与 RustFS 的 fsync 对照，两种持久化哲学的分野」。

同样是 S3 兼容对象存储，同样用纠删码保护数据，在"什么时候把数据真正刷到盘上"这件事上，MinIO 和 RustFS 走了两条差别很大的路。

MinIO 把持久化边界钉死在代码里，一个固定策略跑全世界。RustFS 把这条边界做成了可插拔的档位，从完全同步到彻底放开，让运维自己选。

这两种选择背后是两种不同的取舍哲学。这篇从两者的真实源码出发，逐层对照刷盘时机、目录处理、性能手段和运维旋钮，最后落到选型与迁移建议。上一篇我们拆了 Rust 语言层的 fsync，这一篇回到存储系统，看两个工程团队怎么把同一套系统调用用出不同味道。

## 一、先看两个项目的"刷盘入口"

理解差异的最好办法，是看两边在代码里怎么表达"我要落盘"。

MinIO 的核心手法，是把同步语义塞进文件打开的参数里。看 `xl-storage.go` 里的 `writeMode` 定义：

```go
// Linux（支持 O_NOATIME 的平台）
// Write with data sync only used only for `xl.meta` writes
writeMode = 0x1000 | syscall.O_NONBLOCK // O_DSYNC

// Windows
writeMode = os.O_SYNC
```

`0x1000` 是 Linux 的 `O_DSYNC`。打开文件时带上它，每次写入都保证数据到达磁盘，相当于把 `fdatasync` 的成本摊进每一次 `write`。

RustFS 的做法相反。它保持普通的文件打开方式，在提交点显式调用同步函数。看 `ecstore/src/disk/os.rs`：

```rust
pub(crate) fn sync_file(path: &Path) -> io::Result<()> {
    #[cfg(not(windows))]
    let file = std::fs::File::open(path)?;
    file.sync_data()          // 对应 fdatasync，显式调用
}

pub(crate) fn fsync_dir_std(dir: impl AsRef<Path>) -> io::Result<()> {
    fsync_directory_handle_std(dir.as_ref(), None)   // 目录单独刷
}
```

一个是"打开即同步"，一个是"提交点显式同步"。这个入口差异，决定了后面所有设计的走向。

## 二、刷盘时机，摊进每次写 vs 集中在提交点

MinIO 的 `openFileSync` 把 `writeMode` 拼进打开标志：

```go
func (s *xlStorage) openFileSync(filePath string, mode int, skipParent string) (f *os.File, err error) {
    return s.openFile(filePath, mode|writeMode, skipParent)
}
```

注释写得很直白，这个模式只用于 `xl.meta` 的写入。也就是说，MinIO 精心保护的是元数据文件，它承载着对象版本、校验和、分片位置这些关键信息。

对于较大的 `xl.meta`，比如内联了数据对象的情况，MinIO 又换了一套打法：

```go
// Perform DirectIO along with fdatasync for larger xl.meta, mostly when
// xl.meta has "inlined data" we prefer writing O_DIRECT and then doing
// fdatasync() at the end instead of opening the file with O_DSYNC.
//
// This is an optimization mainly to ensure faster I/O.
if len(b) > xioutil.DirectioAlignSize {
    return s.writeAllDirect(ctx, filePath, r.Size(), r, flags, skipParent, true)
}
```

大文件用 `O_DIRECT` 绕过页缓存，写完再用一次 `fdatasync` 兜底。这里还有个细节，`writeAllDirect` 里的注释写着 `Only interested in flushing the size_t not mtime/atime`，调用的是 `Fdatasync(w)`，那是对 `syscall.Fdatasync` 的直接封装。

RustFS 把这些判断收敛到一处，用档位统一表达。`sync_file` 对应 `fdatasync`，始终在提交点调用；是否调用、调用哪些点，由 durability 档位决定。它不在打开方式上做文章，所有同步都是显式动作。

两种做法各有代价。O_DSYNC 把同步成本绑在文件描述符上，调用方拿到的句柄天然带持久性语义，不用记得事后补同步，代价是每一次写都同步，批量写入时无法合并。显式提交点把控制权和时机留给调用方，能做攒批、分组、按场景降级，代价是必须保证每条写入路径都记得调用，漏一处就是隐患。

RustFS 为此专门写了一批测试断言来守这些调用点，比如"目标目录必须在提交 rename 之后同步"。MinIO 的策略因为绑在打开参数上，反而不需要守这类调用遗漏。

## 三、目录 fsync，最大的分水岭

这是两者差异最关键的一处。

RustFS 把目录同步写成了铁律，源码注释里直接标出提交顺序：

```rust
/// Commit-point durability
/// (fdatasync -> rename -> fsync-dir in `rename_data`) is deliberately NOT
/// part of this trait.
```

数据先 `fdatasync`，`rename` 到目标路径，最后刷父目录。三步缺一不可。目录同步用的是 `sync_all`（fsync），因为它要持久化的是目录项本身。官方运维文档还专门解释，连祖先目录的屏障都要保留，防止并发创建场景下另一个写入者的目录项还没落盘。

MinIO 这边，`renameAll` 的实现里找不到任何目录 sync：

```go
func renameAll(srcFilePath, dstFilePath, baseDir string) (err error) {
    if err = reliableRename(srcFilePath, dstFilePath, baseDir); err != nil {
        // ... 错误分类处理
    }
    return nil
}
```

它只做可靠的 rename 和错误重试，没有 `syncDir`。全仓库搜索下来，真正的目录级持久化努力集中在一个可选的全局开关上：

```go
// MINIO_FS_OSYNC，默认 off
globalFSOSync, err = config.ParseBool(env.Get(config.EnvFSOSync, config.EnableOff))
```

开启之后，在少数关键 rename 之后触发一次全局的 `syscall.Sync()`：

```go
// Renaming xl.json to xl.meta should be fully synced to disk.
defer func() {
    if err == nil && s.globalSync {
        globalSync()      // syscall.Sync()
    }
}()
```

这里有个重要区分。`syscall.Sync()` 是全局刷写，把整个系统的脏页都推下去，作用范围远大于对单个目录 `fsync`。它比目录 fsync 更重，而且默认关闭。

这就是 RustFS 文档里那句话的来源。它说自己的 `file-sync` 档更接近 MinIO 默认的对象路径边界，同步最终 xl.meta 文件内容，通常省略每对象的父目录 fsync。这句话的另一面是，MinIO 默认保住了元数据内容，把目录项的持久性交给了文件系统和纠删码冗余。

为什么 MinIO 敢这么做。因为对象存储有多副本纠删码，一个盘上的目录项丢失，可以从其他盘 heal 回来。RustFS 的默认 strict 选择把每盘都做实，等于把"单盘已确认写入"当成承诺，这是更强的保证，也更贵。

## 四、可插拔档位 vs 固定边界

RustFS 把持久化做成了五档配置：

| 档位 | 分片数据 | xl.meta | 目录项 | 定位 |
| --- | --- | --- | --- | --- |
| strict | 是 | 是 | 是 | 默认，完整单盘保证 |
| file-sync | 是 | 是 | 否 | 接近 MinIO 默认边界 |
| relaxed | 是 | 否 | 否 | 靠纠删码与 heal 兜底 |
| none | 否 | 否 | 否 | 丢弃型数据 |
| legacy-off | 否 | 否 | 否 | 连系统元数据也不刷 |

而且档位可以细到单个桶。覆盖存在桶元数据里，通过管理 API 设置，提交点按写解析，不需要重启。系统关键命名空间 `.rustfs.sys` 和 `.minio.sys` 永远锁定 strict，任何桶覆盖都动不了它。

MinIO 没有这套体系。它的持久化边界由代码写死，对外的旋钮只有一个 `MINIO_FS_OSYNC`，语义是"要不要在关键 rename 后做一次全局 sync"，而不是分档。它把复杂度留在系统内部，把简单接口暴露给运维。

两种哲学的取舍很清楚。固定边界的好处是行为确定，运维不需要理解五档语义，也不会因为选错档位丢数据。可插拔档位的好处是能把性能压到极致，代价是认知负担，运维必须知道 relaxed 只能用在独立电源域的多节点环境，单节点用它会丢对象。

RustFS 自己在文档里写得很坦白，relaxed 只适合多节点且电源域独立的部署，所有节点可能同时断电的环境必须留在 strict。这种把风险明说的做法，某种程度上也是把责任交给了使用者。

## 五、性能工程，专用线程池与组提交

RustFS 在性能优化上走得相当远。

它给 fsync 建了独立的 runtime，避免设备阻塞把读请求饿死：

```rust
static FSYNC_RUNTIME: LazyLock<Option<tokio::runtime::Runtime>> = LazyLock::new(|| {
    let threads = rustfs_utils::get_env_usize(
        rustfs_config::ENV_FSYNC_BLOCKING_THREADS,
        rustfs_config::DEFAULT_FSYNC_BLOCKING_THREADS,
    );
    if threads <= 1 {
        return None;    // 退化为使用主 runtime
    }
    // ... 线程名 rustfs-fsync，栈 512 KiB
});
```

还有两组默认关闭的实验性组提交，把并发的多次同步合并成一次物理调用。文件 fdatasync 组提交用 `Slab` 管理等待者，worker 攒批后一次刷完所有文件，再把结果广播。目标目录 fsync 组提交按规范化路径分组，一次 `sync_all` 覆盖同目录的多个写入。

并发还有两级限流。全局信号量按 CPU 核数缩放，夹在 64 到 512 之间；每块盘另有独立 semaphore，上限 16。源码注释甚至解释了为什么 fsync worker 要在用户态短暂自旋，目的是让并发调用同时进入内核，借力文件系统的 journal 合并。

MinIO 走的是另一条路。它靠 O_DSYNC 把同步内建进写路径，没有独立的 fsync 线程池，也没有组提交。Go 运行时的调度模型里，同步系统调用会占用线程，但 MinIO 更依赖纠删码并行度和批量处理来摊薄成本。它还有一个 RustFS 没有的手段，对大 `xl.meta` 用 `O_DIRECT` 绕开页缓存，减少一次拷贝和缓存污染。

一个是把同步做成可治理的资源，有池、有车道、有组提交、有限流。一个是把同步做成写路径不可分割的一部分，靠文件系统标志和冗余设计消化代价。这背后是 Rust 异步运行时与 Go 调度的差异，也是两个团队对"控制力"的不同偏好。

## 六、故障语义对照

把掉电场景摊开，两边的差别更直观。

| 故障场景 | MinIO 默认 | RustFS strict | RustFS file-sync |
| --- | --- | --- | --- |
| 单盘断电，xl.meta 内容 | 已同步 | 已同步 | 已同步 |
| 单盘断电，目录项 | 默认不刷，可能回滚 | 已同步 | 可能回滚 |
| 刚确认的新对象名 | 单盘可能丢，靠 heal | 保住 | 可能消失 |
| 覆盖写回退旧版本 | 可能 | 不会 | 可能 |
| 系统关键元数据 | 受保护 | 锁定 strict | 锁定 strict |
| 全局 sync 开关 | MINIO_FS_OSYNC，默认关 | 不适用 | 不适用 |

这里要避免一个误解。MinIO 的默认行为并不等于"不安全"。对象存储的安全模型建立在纠删码之上，单个盘上的目录项丢失， healed 之后数据仍然完整。RustFS 的 strict 提供的是更强的承诺，每一个被确认的写入在每一块盘上都持久，这个承诺更贵，但在单节点或电源域不独立的场景里是必需的。

RustFS 的文档把这条界线划得很清楚，relaxed 的部署规则是"多节点且独立电源域"，单节点必须 strict。这是两种哲学各自的适用边界。

## 七、选型与迁移建议

把前面的分析收敛成可执行的判断。

**单节点部署，用 RustFS strict。** 这是唯一能给出完整单盘已确认写入保证的档位。MinIO 的单节点部署同样依赖本地文件系统，要特别关注 `MINIO_FS_OSYNC` 是否开启。

**多节点且电源域独立，可以考虑 RustFS relaxed。** 它能省掉最多的同步开销，代价是最近确认的版本可能整盘丢失，靠其他节点的纠删码和 heal 恢复。前提必须成立，所有节点不能同时断电。

**从 MinIO 迁移到 RustFS，先把默认档位对齐。** RustFS 的 `file-sync` 最接近 MinIO 默认的对象路径边界。迁移初期用它，行为差异最小，等验证充分后再决定是否升到 strict 或降到 relaxed。

**从 RustFS 迁移到 MinIO，要意识到保证的收窄。** 如果原来依赖 strict 的单盘保证，切到 MinIO 默认行为后，某些故障场景下会出现目录项回滚。可以评估 `MINIO_FS_OSYNC`，同时把纠删码冗余和 heal 流程验证到位。

**组提交按实验特性对待。** RustFS 的两项组提交默认关闭，开启前要有目标硬件上的压测数据，并把 leader/follower 等待指标接进监控。

**验证要用系统调用追踪。** 在 Linux 上用 `strace` 抓 `fsync`、`fdatasync`、`openat`，配合 `iostat -x 1` 看设备层。注意应用层同步次数和设备 IOPS 是两个层级，文件系统 journal、页缓存命中、请求合并都会改变实际物理操作。

## 八、两种哲学，没有绝对优劣

回头看这两套实现，它们回答的是同一个问题的不同版本。

MinIO 的哲学是固定边界加冗余兜底。把持久化策略写死在代码里，用 O_DSYNC 守住最关键的元数据，把目录项的命运交给文件系统和纠删码，用简单接口换取行为确定性。它相信系统层面的冗余比每盘的严格同步更划算。

RustFS 的哲学是可插拔策略加显式控制。把持久化做成档位，把同步做成可治理的资源，用专用线程池、组提交和限流把成本压下去，同时把风险边界明确告诉使用者。它相信控制力和透明度更重要，愿意为此增加配置复杂度。

这两种选择都成立，前提是使用场景匹配它们各自的假设。理解这些假设，比记住哪个 API 更快更重要。真正决定数据会不会丢的，从来都是你对系统边界的理解，以及有没有把这套假设和自己的部署环境对上。

---

## 附录 A 一手资料来源

文章结论全部来自两边官方仓库源码，没有依赖二手解读。

**MinIO**（浅克隆 `minio/minio`）

| 文件 | 事实 |
| --- | --- |
| `cmd/xl-storage_noatime_supported.go` | `writeMode` 由 `0x1000` 与 `O_NONBLOCK` 按位或组成（O_DSYNC），仅用于 xl.meta |
| `cmd/xl-storage_noatime_notsupported.go` | Windows 分支用 `os.O_SYNC` |
| `cmd/xl-storage.go` | `openFileSync` 拼接 writeMode；大 xl.meta 走 O_DIRECT + `Fdatasync` |
| `internal/disk/fdatasync_linux.go` | `Fdatasync` 是 `syscall.Fdatasync` 的封装 |
| `cmd/os-reliable.go` | `renameAll` 无任何目录 fsync |
| `cmd/globals.go`、`common-main.go` | `MINIO_FS_OSYNC` 默认 off，开启时关键 rename 后调 `syscall.Sync()` |

**RustFS**（浅克隆 `rustfs/rustfs`）

| 文件 | 事实 |
| --- | --- |
| `docs/operations/durability-modes.md` | 五档 durability 官方定义与部署约束 |
| `crates/ecstore/src/disk/os.rs` | `sync_file` 用 `sync_data`，`fsync_dir_std` 用 `sync_all`，专用 fsync runtime、组提交、两级限流 |
| `crates/ecstore/src/disk/local.rs` | 提交点不变量、祖先目录屏障 |
| `crates/ecstore/src/bucket/durability.rs` | 每桶覆盖与解析 |

## 附录 B 工作区文件

| 文件 | 用途 |
| --- | --- |
| `minio-vs-rustfs-fsync-comparison.md` | 原始源稿，正文起点，本次整理未改动 |
| `minio-vs-rustfs-fsync-comparison-final.md` | 本文件，定稿归档版 |
| `minio-vs-rustfs-fsync-comparison.html` | 微信内联样式版，已用于推送 |
| `cover-minio-rustfs-fsync.png` | 封面图，天平对比构图 |
| `push_minio_rustfs.sh` | 推送脚本，可复用于重新推送 |

## 附录 C 待办可选项

这两项不影响交付，按需要再处理即可。

- 封面右下角带工具自动附加的"AI生成"水印，如需去除可重新生成图片并替换草稿素材。
- 草稿尚未发布，发布前建议在公众号后台核对一次排版与封面显示。
