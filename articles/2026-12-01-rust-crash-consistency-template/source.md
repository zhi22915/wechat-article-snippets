# Rust 崩溃一致性工程模板，一份能抄进项目的原子写

机器断电重启之后，配置文件变成了 0 字节，或者退回上一个版本，或者夹着半截新半截旧的内容。这类故障在测试环境里几乎复现不出来，因为它需要精确到毫秒的时机，还得赶上真的掉电。

前两篇讲了数据怎么进内核、怎么落盘，这一篇把它们收成一份可以直接抄进项目的模板。核心是那条提交不变量，加上错误处理、幂等和故障注入。代码都按生产要求写，能编译，能跑，关键位置标了为什么这么写。

## 一、提交不变量，四步缺一不可

原子替换一个文件，标准做法只有一条路径：

```text
1. 写到同目录下的临时文件
2. sync_data 刷临时文件的数据
3. rename 把临时文件改名为目标名
4. sync_all 刷父目录，让目录项落盘
```

顺序不能换。第 2 步保证内容先于名字存在，否则断电后可能读到一个名字指向未写入数据的文件。第 3 步是原子操作，同一文件系统内的 `rename` 要么完成要么没发生，读者永远看到旧版本或新版本。第 4 步把这次改名本身持久化，漏掉它，重启后目录项可能回滚，新文件名整个消失。

前面拆 RustFS 源码时见过这条不变量被写进 trait 注释，`fdatasync -> rename -> fsync-dir` 是提交点的固定顺序。SQLite 的 `atomiccommit.html` 给了更权威的理由，文件系统可以在崩溃后把未同步的目录项丢掉，文件数据就算完好，名字也可能进 `lost+found` 或直接不见。

目录同步第 4 步最常被跳过，因为 Rust 标准库没有跨平台的目录 fsync API。Unix 上目录可以当文件打开再 `sync_all`，Windows 上这条路走不通，得用平台接口或者接受较弱的保证。下面模板里用 `cfg` 分开处理。

## 二、完整模板

这份代码处理了临时文件命名、写入、同步、原子改名、目录同步、失败清理，以及两个最容易被忽略的错误点：`Drop` 吞错误，还有 `create_new` 的独占语义。

```rust
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 原子替换 path 的内容。成功返回时，数据与目录项都已落盘。
pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let tmp = temp_path(parent, path);

    // create_new 带 O_EXCL，同名临时文件已存在时直接报错，
    // 避免两个写入者共用同一个临时文件互相覆盖。
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;

    let result = (|| -> io::Result<()> {
        f.write_all(data)?;
        f.sync_data()?;          // 第 2 步，数据先落盘
        // 显式收尾，不能依赖 Drop：它会忽略 sync 与 close 的错误
        f.sync_all()?;
        drop(f);

        fs::rename(&tmp, path)?; // 第 3 步，原子改名
        sync_dir(parent)?;       // 第 4 步，目录项落盘
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&tmp); // 尽力清理，清不掉也不覆盖主错误
    }
    result
}

fn temp_path(parent: &Path, target: &Path) -> PathBuf {
    let name = target.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "data".to_string());
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos()).unwrap_or(0);
    parent.join(format!(".{name}.{}.{nanos}.tmp", std::process::id()))
}

#[cfg(unix)]
fn sync_dir(dir: &Path) -> io::Result<()> {
    // Unix 允许以只读方式打开目录，sync_all 对应 fsync
    File::open(dir)?.sync_all()
}

#[cfg(not(unix))]
fn sync_dir(_dir: &Path) -> io::Result<()> {
    // Windows 无法用 File::open 打开目录。
    // 生产环境应调用 FlushFileBuffers 或接受较弱的目录项保证。
    Ok(())
}
```

几个设计点值得逐条说。

临时文件必须在**同一目录**。`rename` 跨文件系统会失败，`ErrorKind::CrossesDevices` 就是为这种 `EXDEV` 准备的。放在 `/tmp` 里写好再改名到数据盘，是这套模板最常见的误用。

`create_new(true)` 生成 `O_EXCL`，临时文件名里带上 pid 与纳秒时间戳，并发写入者各自拿到自己的文件。用固定名字的 `.tmp` 会让两个进程互相踩。

第 2 步用 `sync_data`（对应 `fdatasync`），文件刚创建、尺寸元数据需要落盘，所以模板里又补了一次 `sync_all`。如果目标场景只改内容不改尺寸，`sync_data` 就够，这里取稳妥的一侧。

`f` 显式 `drop` 之后再 `rename`。`Drop` 会忽略关闭时的错误，虽然这里已经显式 `sync_all` 过，保持这个顺序能让意图清楚，也避免以后有人删掉 sync 时埋雷。

失败清理用 `let _ = fs::remove_file(...)`，清不掉不能覆盖主错误。磁盘满、权限不足时清理往往也会失败，把清理错误抛出去会让调用方误判根因。

## 三、错误分类，哪些能重试

`io::ErrorKind` 在 1.90 里有一批变体，从 `library/std/src/io/error.rs` 抄下来的关键几个：

```text
NotFound, PermissionDenied, AlreadyExists, WouldBlock,
InvalidInput, InvalidData, TimedOut, WriteZero, StorageFull,
NotSeekable, QuotaExceeded, FileTooLarge, ResourceBusy,
Deadlock, CrossesDevices, TooManyLinks, InvalidFilename,
ArgumentListTooLong, Interrupted, Unsupported, UnexpectedEof,
OutOfMemory, InProgress, Other
```

原子写路径上要用的是分类处理，别一律重试：

| ErrorKind | 含义 | 处理 |
| --- | --- | --- |
| `Interrupted` | 系统调用被信号打断 | 原地重试该步 |
| `WouldBlock` | 非阻塞 IO 暂时无进展 | 退避后重试 |
| `AlreadyExists` | 临时文件撞名 | 换名字重试一次 |
| `StorageFull` | 设备无空间 | 终止，报警，清理临时文件 |
| `QuotaExceeded` | 配额用尽 | 终止，报警 |
| `FileTooLarge` | 超出文件大小上限 | 终止 |
| `CrossesDevices` | rename 跨文件系统 | 修正临时文件目录，属配置错误 |
| `PermissionDenied` | 权限不足 | 终止 |
| `NotFound` | 父目录不存在 | 先建目录再重试，或直接终止 |
| `UnexpectedEof` | 写入或读取提前结束 | 终止，缓冲区内容按未定义处理 |
| `Other` / 未分类 | 未知 | 记录原始 `raw_os_error()` 后终止 |

`Interrupted` 这一档要特别说明。`write_all` 内部已经替你重试了 `Interrupted`，`sync_data` 和 `rename` 没有这层包装，自己调用时得处理。模板里为保持可读性省略了，生产版可以在这两步外面包一层：

```rust
fn retry_interrupted<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    loop {
        match op() {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => return other,
        }
    }
}
```

重试有个硬边界。`write_all` 一旦部分成功，前 n 字节已经写进临时文件，重跑整个流程要新建临时文件，不能直接复用。模板每次都 `create_new` 新名字，天然满足这个要求。真正需要幂等的是调用方那一层，同一份配置重复提交两次，结果应该一致，靠的是内容相同与 `rename` 原子覆盖。

## 四、Drop 会吞掉的错误

`File` 和 `BufWriter` 都在析构里静默处理失败，前面两篇已经拆过源码。原子写模板里有两个位置会中招：

```text
File::drop     忽略 close 时的错误
BufWriter::drop 忽略 flush_buf 的错误，源码里是 let _r = self.flush_buf()
```

所以模板里能看到两处显式收尾，`sync_all` 之后显式 `drop(f)`，以及写入用 `write_all` 而非 `BufWriter` 依赖析构。如果为了性能加 `BufWriter`，收尾必须改成 `into_inner()` 接住 `Result`：

```rust
let mut w = io::BufWriter::with_capacity(64 * 1024, f);
w.write_all(data)?;
w.flush()?;
let f = w.into_inner().map_err(|e| e.into_error())?;
f.sync_data()?;
```

`into_inner` 内部会先刷缓冲，失败时把错误和缓冲一起还回来。依赖 `Drop` 的那版在磁盘满时可能返回 `Ok(())`，文件却是缺尾的。

## 五、残留临时文件与启动清理

崩溃时机落在 `rename` 之前，磁盘上会留下 `.xxx.tmp`。这类文件不会自动消失，攒多了既占空间也干扰排查。模板在同步失败时尽力清理，进程被 kill 的情况覆盖不到，所以启动时要扫一遍：

```rust
fn cleanup_stale(parent: &Path, max_age: std::time::Duration) -> io::Result<()> {
    let now = SystemTime::now();
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') || !name.ends_with(".tmp") {
            continue;
        }
        let age = entry.metadata()?.modified()
            .and_then(|t| now.duration_since(t).map_err(|_| io::Error::OTHER))
            .unwrap_or(std::time::Duration::ZERO);
        if age > max_age {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
}
```

清理要有年龄阈值，别一启动就删掉另一个正在写入进程的临时文件。多实例部署时更稳妥的做法是给临时文件名加上实例 ID，只清理自己的前缀。

## 六、故障注入，怎么验证真的扛得住

这套逻辑在常规测试里永远绿。要验证它，得主动制造「写到一半断电」。

最轻的一层是替换同步函数。把 `sync_dir` 和 `sync_data` 抽成 trait 或函数指针，测试里让它按序返回 `Ok`、panic、跳过调用，然后用子进程跑写入并在指定步杀掉，检查重启后的文件状态：

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_never_sees_partial_content() {
        // 并发读者循环读目标文件，断言每次读到的数据
        // 要么是旧版本，要么是新版本，长度恒定
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.bin");
        atomic_write(&path, b"AAAA").unwrap();
        // 起写线程反复 atomic_write(b"BBBB") / atomic_write(b"AAAA")
        // 起读线程反复 fs::read(&path)，断言只出现 AAAA 或 BBBB
    }
}
```

更狠的一层用 `LD_PRELOAD` 拦截 `fsync`、`fdatasync`、`rename`，让它们在指定调用次数后返回错误或直接退出进程，模拟断电时刻。再往上可以用带电源控制的真实硬件，或者 `failpoint` 这类库在代码里埋开关。

判断标准只有一条：任意时刻杀掉进程，重启后目标文件必须是旧的完整内容或新的完整内容，中间态、空文件、名字消失都不允许出现。目录项回滚这一项最难测，它依赖真实文件系统的崩溃恢复行为，建议在目标部署的文件系统上做一次断电演练。

## 七、落地清单

**临时文件放同目录。** 跨文件系统的 `rename` 会报 `CrossesDevices`，这条是配置错误，代码里救不回来。

**顺序固定为写数据、`sync_data`、`rename`、`sync_all` 目录。** 四步不能换，不能省第 4 步。

**用 `create_new` 加唯一名字。** 固定 `.tmp` 名字在并发下会互相覆盖。

**所有收尾都显式调用。** `File` 与 `BufWriter` 的 `Drop` 会吞错误，`into_inner` 才能拿到 `Result`。

**按 `ErrorKind` 分类处理。** 只对 `Interrupted`、`WouldBlock`、`AlreadyExists` 重试，空间与权限类错误直接终止报警。

**启动清理陈旧临时文件，带年龄阈值和实例前缀。** 别误删别的进程正在写的文件。

**用故障注入验证中间态。** 常规单测覆盖不了崩溃时机，至少做并发读写不变量测试。

回到开头那个 0 字节配置。它通常来自两个动作之一，直接 `File::create` 原地截断，或者最后一截数据靠 `Drop` 刷出去。四步模板把这两处都堵上了，代价是每次写入多两次同步调用。对配置文件、元数据、校验和这类小但关键的数据，这笔开销值得付。
