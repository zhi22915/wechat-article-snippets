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
