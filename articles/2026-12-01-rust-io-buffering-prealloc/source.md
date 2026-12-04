# Rust 文件 IO 缓冲与预分配，从 BufWriter 到 fallocate

一个导出服务把百万行记录写进 CSV，压测时慢得离谱。代码看着没毛病，`write_all` 一行一行写，磁盘也是 NVMe。后来用 `strace -c` 数了一下系统调用，同样是写 1 GiB 数据，别人的服务发出 128 次 `write`，它发出了 1600 万次。

差别只在一层缓冲。这篇从标准库源码出发，把文件 IO 里最影响性能、也最容易踩坑的几件事讲清楚：缓冲怎么选、错误怎么被吞掉、`set_len` 到底做了什么、预分配为什么不能靠它、页缓存与 `O_DIRECT` 什么时候该绕开。上一篇讲 `fsync` 是数据怎么落盘，这一篇往上游走一步，讲数据怎么先到内核。

## 一、File 本身不带缓冲

先看官方文档那句容易被跳过的话。

```rust
// std::fs::File 文档
// File does not buffer reads and writes. For efficiency, consider
// wrapping the file in a BufReader<File> or BufWriter<File> when
// performing many small read or write calls.
```

`File` 的每次 `write` 都会落到一次系统调用。对 100 字节的记录写一万次，就是一万次用户态到内核态的切换。这个成本跟磁盘快慢无关，NVMe 也救不了。

标准库给的缓冲默认尺寸是 8 KiB，定义在 `library/std/src/sys/io/mod.rs`：

```rust
pub const DEFAULT_BUF_SIZE: usize =
    if cfg!(target_os = "espidf") { 512 } else { 8 * 1024 };
```

`BufWriter::new` 与 `BufReader::new` 都用这个值。它对大量小写入够用，对大块顺序写就偏小了。缓冲区该开多大，后面第六节给一张对照表。

还有一句同样重要的话藏在 `File` 文档开头：

```text
Files are automatically closed when they go out of scope.
Errors detected on closing are ignored by the implementation of Drop.
Use the method sync_all if these errors must be manually handled.
```

关闭时的错误会被 `Drop` 忽略。这句话是后面所有坑的源头。

## 二、BufWriter 的 Drop 会把错误吞掉

这是最隐蔽的一处。看 `BufWriter` 的 `Drop` 实现，注释写得毫不掩饰：

```rust
impl<W: ?Sized + Write> Drop for BufWriter<W> {
    fn drop(&mut self) {
        if !self.panicked {
            // dtors should not panic, so we ignore a failed flush
            let _r = self.flush_buf();
        }
    }
}
```

`let _r = self.flush_buf();`。缓冲里最后那点数据尝试刷出去，刷失败了，错误直接丢掉。析构函数不能 panic，标准库选了静默。

后果很具体。写满 8 KiB 的整数倍之后剩下几百字节，程序正常退出，函数返回 `Ok(())`，磁盘上的文件却是缺尾的。磁盘满、配额超限、设备掉线，全都会走这条路。前面几篇文章里反复出现的「导出空文件」，一半的根因在这里。

正确做法是显式收尾，用 `into_inner` 拿到刷新结果：

```rust
use std::fs::File;
use std::io::{BufWriter, Write};

fn write_records(path: &str, records: &[&str]) -> std::io::Result<()> {
    let file = File::create(path)?;
    let mut w = BufWriter::with_capacity(64 * 1024, file);

    for r in records {
        writeln!(w, "{r}")?;
    }

    // flush 把缓冲刷进内核页缓存，返回错误
    w.flush()?;

    // into_inner 再刷一次并交还 File，能捕获遗漏的写入错误
    let file = w.into_inner().map_err(|e| e.into_error())?;

    // 到这里只保证数据进了页缓存，落盘还要 sync_all
    file.sync_all()?;
    Ok(())
}
```

`into_inner` 的签名是 `Result<W, IntoInnerError<BufWriter<W>>>`，它内部会先 `flush_buf`，失败时把错误和缓冲一起还给你。`into_parts` 则完全不刷，只拆出 writer 和未写数据，别在需要持久化的路径上用它。

这里要分清两件事。`flush` 只管用户态缓冲到内核，跟磁盘没有任何关系。`sync_all` 或 `sync_data` 才负责把页缓存推到设备。三个层次别混：

| 层次 | 动作 | 数据到哪 | 失败被谁吞 |
| --- | --- | --- | --- |
| 用户态缓冲 | `BufWriter::flush` | 内核页缓存 | 显式调用可捕获 |
| 页缓存 | `sync_data` / `sync_all` | 磁盘（或磁盘缓存） | 显式调用可捕获 |
| 关闭文件 | `Drop` | 无 | 静默忽略 |

## 三、write_all 与 read_exact 的边界

`write` 允许部分写，这是 `Write` trait 的契约：

```text
The write method will attempt to write some data into the object,
returning how many bytes were successfully written.
It is not considered an error if the entire buffer could not be written.
```

所以 `write` 返回 `Ok(n)` 且 `n < buf.len()` 是正常情况。直接写一次就当写完，是很多截断文件的来由。`write_all` 把这件事包成循环，源码在 `io/mod.rs`：

```rust
fn write_all(&mut self, mut buf: &[u8]) -> Result<()> {
    while !buf.is_empty() {
        match self.write(buf) {
            Ok(0) => return Err(Error::WRITE_ALL_EOF),  // WriteZero
            Ok(n) => buf = &buf[n..],
            Err(ref e) if e.is_interrupted() => {}       // Interrupted 自动重试
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
```

两个细节值得记住。`Interrupted` 被内部吞掉重试，调用方不用自己处理信号中断。`write` 返回 `Ok(0)` 会转成 `WriteZero`，意思是这个 writer 再也收不下数据了，继续循环只会死转。

读的对应面是 `read_exact`。它跟 `read` 的差别比写更严格：

```text
If this function encounters an "end of file" before completely filling
the buffer, it returns an error of the kind ErrorKind::UnexpectedEof.
The contents of buf are unspecified in this case.
If this function returns an error, it is unspecified how many bytes it
has read.
```

关键在 `buf are unspecified`。`read_exact` 失败后，缓冲区里可能已经混进了部分数据，不能拿来做任何判断。解析定长头部时见到 `UnexpectedEof`，正确反应是丢弃整个缓冲并向上报错，别去猜读到了几个字节。

| API | 短读短写语义 | 中断处理 | 失败后缓冲状态 |
| --- | --- | --- | --- |
| `write` | 允许，返回实际字节数 | 交调用方处理 | 前 n 字节已写 |
| `write_all` | 循环直到全部写入 | `Interrupted` 自动重试 | 前 n 字节已写，不可回滚 |
| `read` | 允许，返回实际字节数 | 交调用方处理 | 前 n 字节有效 |
| `read_exact` | 循环直到填满 | `Interrupted` 自动重试 | 未定义，必须丢弃 |

`write` 与 `write_all` 还有一个共同点，成功只代表数据进了内核，跟持久化无关。前面几篇讲 `fsync` 时那道关卡在这里依然成立。

## 四、set_len 只改长度，不分配空间

预分配这块最容易想当然。`File::set_len` 的实现只有一行：

```rust
pub fn set_len(&self, size: u64) -> io::Result<()> {
    self.inner.truncate(size)
}
```

底层是 `ftruncate`。把 1 GiB 的文件「扩」出来，文件系统只改了 inode 里的长度元数据，中间那 1 GiB 是空洞，读出来全是零，一个磁盘块都没分配。这就是稀疏文件。

它带来两个真实问题。第一，写到一半才真正分配块，磁盘此时可能已经被别的服务占满，于是写一个看似预留好的文件报出 `StorageFull`。第二，空洞区域首次写入会触发「分配加写入」，块分配器现场找连续空间，碎片越多越慢，写放大和延迟抖动都从这里来。

`ftruncate` 缩小文件同样有坑，文档特意点了一句：

```text
The file's cursor isn't changed. In particular, if the cursor was at the
end and the file is shrunk using this operation, the cursor will now be
past the end.
```

光标不会跟着回退。缩完文件继续 `write`，数据会从旧位置往后写，中间重新长出一段空洞。要接着写就得显式 `seek(SeekFrom::Start(0))`。

标准库到 1.90 都没有稳定的预分配 API，`File` 里搜不到 `allocate` 或 `fallocate`。要真正把块占下来，得走平台接口：

```rust
// Linux: posix_fallocate，真正分配磁盘块并预留空间
use std::os::unix::io::AsRawFd;

fn preallocate(file: &std::fs::File, size: u64) -> std::io::Result<()> {
    let rc = unsafe {
        libc::posix_fallocate(file.as_raw_fd(), 0, size as libc::off_t)
    };
    if rc != 0 {
        return Err(std::io::Error::from_raw_os_error(rc));
    }
    Ok(())
}
```

`posix_fallocate` 返回的是错误码，不走 `errno`，这点跟常见 libc 调用不一样，别用 `last_os_error()`。跨平台项目可以用 `fs4` 之类的 crate 包一层，macOS 上没有 `fallocate`，要靠 `F_PREALLOCATE` 或干脆写零填充。

预分配不是所有场景都该上。往已有文件追加、写小块日志、临时文件，都不需要。它适合提前知道最终尺寸的大文件顺序写：数据库 segment、镜像、视频分片、批量导出。判断依据是「这块空间必须连续且必须存在」，其余情况让文件系统按需分配更省。

## 五、页缓存与 O_DIRECT 的取舍

默认路径下，一次 `write_all` 落到页缓存就返回了，真正的磁盘写入由内核回刷线程稍后完成。这层缓存是性能的主要来源，也是 `fsync` 存在的理由。

`O_DIRECT` 把页缓存绕开，数据直接进设备。它的价值在两点：避免大块顺序写把热点页缓存挤掉，以及减少一次内核态拷贝。代价相当硬：

```text
对齐要求：缓冲区地址、长度、文件偏移都要按逻辑块对齐
常见粒度：512 字节或 4096 字节，视设备与文件系统而定
后果：未对齐的 write 直接返回 EINVAL
```

Rust 里开这个标志要碰 `OpenOptionsExt::custom_flags`，同时自己管对齐内存，`Vec<u8>` 的地址不保证满足要求。前面拆 MinIO 源码时见过它的做法，只对超过 `DirectioAlignSize` 的大 `xl.meta` 启用 `O_DIRECT`，写完再补一次 `fdatasync`。这个分寸很值得抄：小文件走页缓存反而更快，只有大块顺序写才值得付对齐的代价。

还有个容易忽略的点。用了 `O_DIRECT` 依然不等于落盘，它绕过的是缓存，不是设备自带的写缓存。`sync_data` 该调还得调。

| 方案 | 拷贝次数 | 页缓存污染 | 对齐成本 | 适合 |
| --- | --- | --- | --- | --- |
| 默认 `write_all` | 1 | 有 | 无 | 小块、随机、混合负载 |
| `O_DIRECT` | 0 到 1 | 无 | 高 | 大块顺序写、自带缓存的应用 |
| `mmap` + `msync` | 0 | 有 | 页对齐 | 随机读多、只读映射 |

## 六、缓冲区该开多大

`BufWriter::with_capacity` 允许自己定尺寸。没有万能值，按读写模式挑：

| 场景 | 建议容量 | 理由 |
| --- | --- | --- |
| 大量小记录，默认够用 | 8 KiB（默认） | 与标准库一致，内存占用低 |
| 逐行导出、批量写日志 | 64 KiB 到 256 KiB | 摊薄系统调用，命中文件系统预读 |
| 大块顺序写 | 1 MiB 以上 | 接近设备最优 IO 尺寸 |
| `O_DIRECT` 路径 | 对齐粒度的整数倍 | 否则直接 `EINVAL` |
| 高并发多文件 | 偏小 | 每文件一份缓冲，总量乘连接数 |

缓冲区还有个隐藏成本，它是按 writer 实例算的。开 1000 个连接各配 1 MiB，光缓冲就是 1 GiB 常驻内存。第一篇内存背压里算的那笔账，在这里同样要算。

验证别靠感觉。用 `strace -c -e trace=write,read,openat,fsync,fdatasync` 数系统调用次数，配合 `iostat -x 1` 看设备层的 `await` 和 `util`。应用层 write 次数和设备 IOPS 是两个层级，中间还有文件系统 journal、请求合并、页缓存命中，光看其中一个会误判。

## 七、落地清单

把这篇收成可执行的几条。

**小写入必须包 `BufWriter`。** 直接对 `File` 循环 `write` 是性能问题的头号来源。

**收尾用 `flush` 加 `into_inner`。** 依赖 `Drop` 刷缓冲等于放弃错误处理，`into_inner` 的 `Result` 必须接住。

**`flush` 之后要落盘就补 `sync_data` 或 `sync_all`。** 两件事别互相替代。

**大块写入用 `write_all`，头部解析用 `read_exact` 并丢弃失败缓冲。** 别拿 `write` 的返回值当完整写入，别在 `UnexpectedEof` 后猜读了多少字节。

**预分配用 `posix_fallocate` 一类平台接口，`set_len` 只适合改长度。** 需要预留空间时，先确认自己真的需要连续块。

**缩小文件后显式 `seek`。** 光标不跟着 `set_len` 回退，这个坑很安静。

**`O_DIRECT` 只给大块顺序写用，并且照样 `sync_data`。** 对齐成本比想象中高。

回到开头那 1600 万次 `write`。加上一层 64 KiB 缓冲之后，同样的数据量降到一万多次调用，耗时从分钟级回到秒级。代码改动只有一行，代价是得先知道 `File` 不带缓冲，以及 `flush` 到底把数据送到了哪一层。
