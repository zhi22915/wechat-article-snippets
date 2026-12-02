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
