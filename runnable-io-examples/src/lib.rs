//! 四篇文章里出现的公共组件，补全为可编译、可复用的实现。
//!
//! 每个函数都对应原文里的一个片段，注释标注了出处篇目。
//! 各 `examples/*.rs` 演示这些组件的具体用法与边界行为。

use std::fs::{self, File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// 第一篇：缓冲与预分配
// ---------------------------------------------------------------------------

/// 原文《缓冲与预分配》第二节：BufWriter 正确收尾。
///
/// 三层语义写全：flush 进内核 -> into_inner 接住刷新错误 -> sync_all 落盘。
pub fn write_records(path: &Path, records: &[String]) -> io::Result<()> {
    let file = File::create(path)?;
    let mut w = BufWriter::with_capacity(64 * 1024, file);
    for r in records {
        writeln!(w, "{r}")?;
    }
    w.flush()?;
    let file = w.into_inner().map_err(|e| e.into_error())?;
    file.sync_all()?;
    Ok(())
}

/// 原文《缓冲与预分配》第四节：Linux 上真正分配磁盘块。
///
/// 注意 posix_fallocate 返回错误码而不是设置 errno，不能用 last_os_error。
#[cfg(target_os = "linux")]
pub fn preallocate(file: &File, size: u64) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    let rc = unsafe {
        libc::posix_fallocate(file.as_raw_fd(), 0, size as libc::off_t)
    };
    if rc != 0 {
        return Err(io::Error::from_raw_os_error(rc));
    }
    Ok(())
}

/// macOS 没有 posix_fallocate，用 F_PREALLOCATE 兜底。
/// 这是原文"跨平台项目可用 fs4 包一层"的具体落地。
#[cfg(target_os = "macos")]
pub fn preallocate(file: &File, size: u64) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    let mut store = libc::fstore_t {
        fst_flags: libc::F_ALLOCATEALL,
        fst_posmode: libc::F_PEOFPOSMODE,
        fst_offset: 0,
        fst_length: size as libc::off_t,
        fst_bytesalloc: 0,
    };
    let rc = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_PREALLOCATE, &mut store) };
    if rc == -1 {
        return Err(io::Error::last_os_error());
    }
    file.set_len(size)
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn preallocate(file: &File, size: u64) -> io::Result<()> {
    // 其他平台退化写零填充，保证块真实分配。
    file.set_len(size)?;
    let zeros = vec![0u8; 64 * 1024];
    file.rewind()?;
    let mut f = file.try_clone()?;
    let mut left = size;
    while left > 0 {
        let n = left.min(zeros.len() as u64) as usize;
        f.write_all(&zeros[..n])?;
        left -= n as u64;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 第二篇：异步落盘与背压
// ---------------------------------------------------------------------------

/// 原文《异步落盘与背压》第四节：tokio 版 durable_write。
pub async fn tokio_durable_write(path: &Path, data: &[u8]) -> io::Result<()> {
    use tokio::io::AsyncWriteExt;
    let mut f = tokio::fs::File::create(path).await?;
    f.write_all(data).await?;
    // 内部先 complete_inflight().await，再 asyncify(sync_all)
    f.sync_all().await
}

/// 原文《异步落盘与背压》第五节第一层：Semaphore 限并发。
///
/// 附带活跃/峰值并发计数，对应第六节"自己埋点"的可观测做法。
pub struct DiskLimiter {
    pub permits: std::sync::Arc<tokio::sync::Semaphore>,
    active: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    peak: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

impl DiskLimiter {
    pub fn new(n: usize) -> Self {
        Self {
            permits: std::sync::Arc::new(tokio::sync::Semaphore::new(n)),
            active: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            peak: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        }
    }

    /// 当前持有 permit、正在做磁盘 IO 的任务数。
    pub fn active(&self) -> usize {
        self.active.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// 历史峰值并发，用于验证限流是否生效。
    pub fn peak(&self) -> usize {
        self.peak.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub async fn write_durable(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        // 在异步层等 permit：等不到不占阻塞线程。
        let _permit = self
            .permits
            .acquire()
            .await
            .expect("Semaphore 不会在持有引用时被关闭");
        // 拿到 permit 之后才计入"真正在做 IO"的并发。
        use std::sync::atomic::Ordering;
        let cur = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(cur, Ordering::SeqCst);
        let r = tokio_durable_write(path, data).await;
        self.active.fetch_sub(1, Ordering::SeqCst);
        r
    }
}

/// 原文第二篇第五节第二层：按字节预算限流（每字节一个 permit）。
pub struct BudgetLimiter {
    bytes: std::sync::Arc<tokio::sync::Semaphore>,
    budget: usize,
}

impl BudgetLimiter {
    pub fn new(budget: usize) -> Self {
        assert!(budget <= tokio::sync::Semaphore::MAX_PERMITS as usize);
        Self {
            bytes: std::sync::Arc::new(tokio::sync::Semaphore::new(budget)),
            budget,
        }
    }

    /// 当前剩余可借字节数，用于观测背压水位。
    pub fn available(&self) -> usize {
        self.bytes.available_permits()
    }

    pub async fn write(&self, path: &Path, data: &[u8]) -> io::Result<()> {
        let need = data.len().min(self.budget).max(1) as u32;
        let permit = self
            .bytes
            .clone()
            .acquire_many_owned(need)
            .await
            .expect("Semaphore 不会在持有引用时被关闭");
        let r = tokio_durable_write(path, data).await;
        drop(permit);
        r
    }
}

/// 原文第二篇第五节第三层：mpsc 写请求，交给独立线程攒批。
pub struct WriteReq {
    pub path: PathBuf,
    pub data: Vec<u8>,
    pub done: tokio::sync::oneshot::Sender<io::Result<()>>,
}

/// 启动常驻写 worker。用 thread::spawn 而不是 spawn_blocking，
/// 正对应原文"常驻 worker 用专属线程，阻塞池留给短任务"。
pub fn start_writer(mut rx: tokio::sync::mpsc::Receiver<WriteReq>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        while let Some(req) = rx.blocking_recv() {
            let result = sync_write(&req.path, &req.data);
            let _ = req.done.send(result);
        }
    })
}

fn sync_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut f = File::create(path)?;
    f.write_all(data)?;
    f.sync_data()
}

// ---------------------------------------------------------------------------
// 第三篇：崩溃一致性模板
// ---------------------------------------------------------------------------

/// 原文《崩溃一致性模板》第三节：对 sync/rename 这类没有内建重试的系统调用重试 Interrupted。
pub fn retry_interrupted<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    loop {
        match op() {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => return other,
        }
    }
}

/// 生成同目录唯一临时文件名（pid + 纳秒 + 原子序号）。
fn temp_path(parent: &Path, target: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let name = target
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "data".to_string());
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    parent.join(format!(".{name}.{}.{nanos}.{seq}.tmp", std::process::id()))
}

/// 原文《崩溃一致性模板》第一节第 4 步：Unix 上以只读方式打开目录再 fsync。
#[cfg(unix)]
pub fn sync_dir(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

#[cfg(not(unix))]
pub fn sync_dir(_dir: &Path) -> io::Result<()> {
    // Windows 上 File::open 打不开目录，生产应调用 FlushFileBuffers 或接受较弱保证。
    Ok(())
}

/// 原文《崩溃一致性模板》第二节：完整四步原子写。
///
/// 成功返回时，数据与目录项都已落盘；失败时尽力清理临时文件且不覆盖主错误。
pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let tmp = temp_path(parent, path);

    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)?;

    let result = (|| -> io::Result<()> {
        f.write_all(data)?;
        retry_interrupted(|| f.sync_data())?; // 第 2 步
        retry_interrupted(|| f.sync_all())?; // 新文件尺寸元数据也要落盘
        drop(f);

        retry_interrupted(|| fs::rename(&tmp, path))?; // 第 3 步
        retry_interrupted(|| sync_dir(parent))?; // 第 4 步
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// 原文《崩溃一致性模板》第五节：启动时清理陈旧临时文件。
pub fn cleanup_stale(parent: &Path, max_age: Duration) -> io::Result<usize> {
    let now = SystemTime::now();
    let mut removed = 0;
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') || !name.ends_with(".tmp") {
            continue;
        }
        let age = entry
            .metadata()?
            .modified()
            .and_then(|t| now.duration_since(t).map_err(|_| io::Error::other("mtime 在未来")))
            .unwrap_or(Duration::ZERO);
        if age > max_age && fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}
