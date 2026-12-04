# Rust 里的 fsync 与 fdatasync，从标准库源码讲到落地实践

`write_all` 返回 `Ok(())`，数据就算写进磁盘了吗？

很多 Rust 程序员写过这样的代码，导出一份配置，调用 `File::create`，`write_all`，函数返回成功。结果进程崩溃或机器断电之后，文件是空的。日志里没有任何报错，一切看起来都正常。

问题出在一个容易被忽略的事实上。写入系统调用只把数据从用户空间拷到内核的页缓存，返回成功代表字节进了内存缓冲区，离磁盘还有一段路。这段路要靠 `fsync` 或 `fdatasync` 才能走完。

这篇从 Rust 标准库的源码出发，讲清这两个函数在三个平台上到底做了什么，再落到几条能直接用的实战模式。上一篇我们拆了 RustFS 的五档持久化，这一篇回到语言本身，把地基讲透。

## 第一层，先搞清 write flush sync 是三件事

持久化代码里最常混的就是这三个词。它们处在完全不同的层。

`write` 把数据交给内核页缓存。返回的字节数代表拷贝完成，不代表落盘。脏页会由内核在后台某个时刻回写，这个时刻由内核决定，程序控制不了。

`flush` 是应用层的概念。用了 `BufWriter` 这类缓冲包装时，数据先待在用户态的缓冲区里，`flush` 才把它推给内核。它解决的是用户态到内核态这一段。

`sync` 才是内核态到磁盘这一段。`fsync` 把文件数据和元数据一起刷下去，`fdatasync` 通常只刷数据和维护数据检索必需的元数据，跳过那些不影响读取的属性更新，所以往往少几次设备写。

三道关卡串起来才是完整链路。用户缓冲区经 `flush` 到页缓存，再经 `sync` 到磁盘。少做任何一步，持久性承诺就断在那一层。

还有个隐藏的坑。Rust 的 `File` 离开作用域会自动关闭，但关闭时检测到的错误会被 `Drop` 吞掉。标准库文档专门提醒这一点，需要手动处理这类错误就得调用 `sync_all`。磁盘满、IO 错误这些事，很可能在你以为成功返回之后才发生。

## 第二层，标准库源码里发生了什么

Rust 对外只暴露两个方法，签名简单到看不出门道。

```rust
pub fn sync_all(&self) -> io::Result<()> {
    self.inner.fsync()
}

pub fn sync_data(&self) -> io::Result<()> {
    self.inner.datasync()
}
```

源码里有两条别名标注，`sync_all` 标了 `fsync`，`sync_data` 标了 `fdatasync`。真正的行为藏在 `sys/fs` 的平台实现里。把三个主流平台的实现摊开看，差异相当大。

### Linux 和其他 Unix

Linux 上走的是最直接的路径。

```rust
pub fn fsync(&self) -> io::Result<()> {
    cvt_r(|| unsafe { os_fsync(self.as_raw_fd()) })?;
    Ok(())
}

#[cfg(not(target_vendor = "apple"))]
unsafe fn os_fsync(fd: c_int) -> c_int {
    libc::fsync(fd)
}

pub fn datasync(&self) -> io::Result<()> {
    cvt_r(|| unsafe { os_datasync(self.as_raw_fd()) })?;
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "android", /* ... */))]
unsafe fn os_datasync(fd: c_int) -> c_int {
    libc::fdatasync(fd)
}
```

Linux、Android、FreeBSD、OpenBSD、NetBSD、Fuchsia 这些平台，`datasync` 落到真正的 `fdatasync` 系统调用。这是两者语义分离最典型的场景，`sync_data` 能实打实省掉一部分元数据写入。

### 一个例外清单里的平台

标准库为一批没有 `fdatasync` 的平台准备了兜底分支。

```rust
#[cfg(not(any(
    target_os = "android", target_os = "fuchsia", target_os = "freebsd",
    target_os = "linux", target_os = "cygwin", target_os = "netbsd",
    target_os = "openbsd", target_os = "nto", target_os = "hurd",
    target_vendor = "apple",
)))]
unsafe fn os_datasync(fd: c_int) -> c_int {
    libc::fsync(fd)
}
```

在这些平台上，`sync_data` 退化成 `fsync`，一点优化都拿不到。官方文档那句 `some platforms may simply implement this in terms of sync_all` 说的就是这里。写代码时如果把 `sync_data` 当成性能保证，换平台就会落空。

### macOS 的反转

macOS 的实现最出乎意料。两个方法调用的是同一个东西。

```rust
#[cfg(target_vendor = "apple")]
unsafe fn os_fsync(fd: c_int) -> c_int {
    libc::fcntl(fd, libc::F_FULLFSYNC)
}

#[cfg(target_vendor = "apple")]
unsafe fn os_datasync(fd: c_int) -> c_int {
    libc::fcntl(fd, libc::F_FULLFSYNC)
}
```

`F_FULLFSYNC` 比普通的 `fsync` 更强，它会刷新磁盘控制器自身的缓存，力求电池断电时数据也在盘片上。代价是明显更慢。在 macOS 上，`sync_data` 不但没有变轻，还和 `sync_all` 一样重。

这意味着一份追求跨平台性能的代码，在 Linux 上用 `sync_data` 省下的开销，到 macOS 上完全消失。基准测试必须分平台做，拿一个平台的数据推另一个平台是靠不住的。

### Windows

Windows 的差异更直接。

```rust
pub fn fsync(&self) -> io::Result<()> {
    cvt(unsafe { c::FlushFileBuffers(self.handle.as_raw_handle()) })?;
    Ok(())
}

pub fn datasync(&self) -> io::Result<()> {
    self.fsync()
}
```

`datasync` 直接转调 `fsync`，两者都是 `FlushFileBuffers`。在 Windows 上区分这两个方法没有任何意义。

把四行结论整理成表：

| 平台 | sync_all 底层 | sync_data 底层 | 二者是否等价 |
| --- | --- | --- | --- |
| Linux / Android | `fsync` | `fdatasync` | 否，数据语义有差别 |
| macOS | `F_FULLFSYNC` | `F_FULLFSYNC` | 是，且都比普通 fsync 强 |
| Windows | `FlushFileBuffers` | `FlushFileBuffers` | 是 |
| 部分小众 Unix | `fsync` | `fsync` | 是，优化失效 |

这张表是选 API 时的第一手依据。想写出可移植且语义稳定的代码，默认的保守选择是 `sync_all`，只有在确认目标平台是 Linux 且明确接受元数据弱同步时，`sync_data` 才带来实际收益。

## 第三层，目录为什么必须刷

文件刷了，调用 `rename` 改了名字，事情还没完。

`rename` 改的是目录项，也就是文件名到 inode 的映射。这份映射本身也存在磁盘上，也需要刷。只刷文件内容不刷目录，断电后可能出现一种诡异状态，数据块还在，指向它的名字没了。对象因此凭空消失。

SQLite 的官方文档给了这个道理最经典的论证。它提到创建 super-journal 之后，在 Unix 上会同步 journal 所在的目录，目的是确保断电之后这个文件仍然出现在目录里。文档还描述了一种真实故障，断电导致最近改过的文件名被遗忘，文件被挪进 `/lost+found`，恢复程序按原路径找不到 journal，事务回滚因此失效。

Rust 标准库没有提供跨平台的目录同步专用 API。社区的通行做法是把目录当文件打开，再调用 `sync_all`。

```rust
if let Some(dir) = path.parent() {
    if let Ok(dir_handle) = std::fs::File::open(dir) {
        let _ = dir_handle.sync_all();
    }
}
```

这段代码有几个值得注意的地方。用 `File::open` 以只读方式打开目录，在 Linux 上合法。目录的 `sync_all` 在部分平台和文件系统上会返回错误，比如某些网络文件系统，所以这里的处理是 best effort，忽略错误。

忽略错误是个权衡。它保证了一次成功的写入不会因为目录同步不被支持而失败，代价是那个平台上失去 rename 的持久性保证。如果你的部署环境明确支持目录同步，可以把这个错误提升为硬失败，让问题在写入时就暴露出来。

## 第四层，原子写四步法

把前面的结论拼起来，就得到工业界通用的原子写模板。

```rust
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

pub fn atomic_write(path: &Path, contents: &[u8]) -> io::Result<()> {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    // 步骤一，临时文件与目标同目录，保证 rename 在同一个文件系统内
    let tmp = dir.join(format!(".{}.tmp", std::process::id()));
    let mut file = File::create(&tmp)?;
    file.write_all(contents)?;

    // 步骤二，刷数据，让内容先于目录项落盘
    file.sync_all()?;
    drop(file);

    // 步骤三，原子替换，读者只会看到旧文件或新文件
    fs::rename(&tmp, path)?;

    // 步骤四，刷目录，让这次改名本身持久化
    if let Ok(dir_handle) = File::open(dir) {
        let _ = dir_handle.sync_all();
    }
    Ok(())
}
```

顺序不能调。先刷文件再 `rename`，避免目录项先落盘而数据块还在页缓存，那种情况下重启会看到一个长度为零的新文件。这就是延迟分配带来的经典故障，目录项写入被日志记录了，数据块还没分配。

临时文件必须和目标在同一个目录。跨文件系统的 `rename` 会退化成拷贝加删除，原子性随之消失。并发写入时临时文件名要带进程号或时间戳，避免互相覆盖。出错路径上要清理临时文件，别在目录里留下垃圾。

这套模式解决的是两件事。原子性让读者看不到写了一半的文件，持久性让断电后不会退回旧版本或拿到空文件。

## 第五层，BufWriter 的坑

回到开头那个导出空文件的案例。

用 `BufWriter` 包装文件之后，所有 `write_all` 都返回 `Ok`，数据可能还堆在用户态缓冲区。函数返回时 writer 被 drop，drop 会尝试把缓冲区吐出去，但这一步的错误会被忽略。文件系统满了，真正的失败发生在函数已经汇报成功之后。

修复方式是在返回前显式 `flush`，并且处理它的错误。

```rust
let mut writer = BufWriter::new(File::create(path)?);
writer.write_all(contents)?;
writer.flush()?;   // 用户缓冲区交给内核，错误在这里暴露
```

`flush` 之后数据到了页缓存，还没有落盘。需要持久化保证时，接着拿到底层的 `File` 再同步。

```rust
writer.get_ref().sync_all()?;
```

这三个动作各有分工。`flush` 管用户态到内核，`sync_all` 管内核到磁盘，错误处理要把两者都罩住。把它们混成一步，或者依赖 drop 隐式完成，都是在赌运气。

标准库文档里那句关于 `Drop` 忽略关闭错误的提醒，在 `BufWriter` 场景里体现得尤其明显。

## 第六层，异步 Rust 里的 sync

`tokio::fs::File` 提供了同名的 `sync_all` 和 `sync_data`，实现比同步版本复杂。

```rust
pub async fn sync_all(&self) -> io::Result<()> {
    let mut inner = self.inner.lock().await;
    inner.complete_inflight().await;

    let std = self.std.clone();
    asyncify(move || std.sync_all()).await
}
```

两件事值得注意。

第一，`complete_inflight()` 会先等所有在途的读写操作完成。tokio 的异步写可能在后台任务里排队，直接同步会有竞态。这一步把队列排空，保证你同步的是已经写完的数据。自己用 `spawn_blocking` 手动包装同步文件时，很容易漏掉这一步。

第二，`asyncify` 最终落到 `spawn_blocking`。

```rust
pub(crate) async fn asyncify<F, T>(f: F) -> io::Result<T>
where
    F: FnOnce() -> io::Result<T> + Send + 'static,
    T: Send + 'static,
{
    match spawn_blocking(f).await {
        Ok(res) => res,
        Err(_) => Err(io::Error::other("background task failed")),
    }
}
```

`fsync` 是阻塞系统调用，会占住一个阻塞线程直到设备响应。高并发下大量同步请求能把这个线程池打满，连累其他阻塞任务。上一篇讲的 RustFS 专门给 fsync 建独立 runtime，正是针对这个问题。普通应用至少要做并发限流，用信号量卡住同时进行的同步数量。

异步代码里还有个顺序陷阱。`asyncify` 闭包里拿到的是同步 `File` 句柄，如果写操作用的是另一个 tokio 文件句柄且没等待完成，同步的可能不是同一批数据。用同一个 `tokio::fs::File` 并按序 `await`，是避免这类问题的最简单方式。

## 一份速查清单

把前面的结论浓缩成可执行的判断。

| 场景 | 做法 | 理由 |
| --- | --- | --- |
| 只关心写成功 | `write_all` 并检查错误 | 字节进了页缓存 |
| 用了 BufWriter | 返回前显式 `flush` | drop 吞掉缓冲错误 |
| 需要断电不丢内容 | `sync_all` | 跨平台语义最稳 |
| Linux 上追性能 | 评估 `sync_data` | 可省元数据写入 |
| macOS / Windows | `sync_all` 即可 | 两者本来等价 |
| 改文件名或建新文件 | 刷父目录 | 目录项也要落盘 |
| 替换重要文件 | 原子写四步法 | 兼顾原子性与持久性 |
| 异步高并发同步 | 限流并考虑独立线程池 | fsync 会占住阻塞线程 |

还有三条容易踩的边界。跨文件系统的 `rename` 不原子，临时文件要与目标同目录。目录同步在部分平台会报错，按业务需要决定忽略还是提升为硬失败。`sync_data` 的元数据弱同步在 Linux 上可能让文件长度落后于数据，对追加写场景要格外小心。

## 一点不同的视角

持久化这件事上，Rust 给出的工具其实很朴素。两个方法，一层薄薄的跨平台封装，剩下的全靠调用方把顺序和边界安排对。

标准库把平台差异尽力抹平了，却没法让它们在语义上完全一致。macOS 的 `F_FULLFSYNC` 和 Linux 的 `fdatasync` 走在两个极端，一个比预期更强，一个比预期更弱。写可移植代码时，把 `sync_all` 当默认值，把 `sync_data` 当 Linux 专属优化，是更稳的思路。

真正决定数据会不会丢的，关键在于几个动作的有无。有没有在 `rename` 之后刷目录，有没有在返回前 `flush` 缓冲区，有没有意识到 drop 会吞错误。选哪个 API 反而排在后面。这些细节不写在类型系统里，只能靠对机制的理解补上。

回到开头那个空文件。根子在于把 write 的成功当成了落盘的成功。搞清那三道关卡，这类故障就能在写代码时避开。
