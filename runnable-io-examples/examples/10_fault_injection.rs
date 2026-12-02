//! 第三篇示例二：故障注入 —— 模拟"写到一半断电"，验证提交不变量。
//!
//! 运行：cargo run --example 10_fault_injection
//! 演示点：把 sync 函数抽象成可注入的钩子，在第 N 步之后"崩溃"，
//!         重启后目标文件必须是旧内容或新内容，不留中间态。

use std::env::temp_dir;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rust_io_examples::{cleanup_stale, sync_dir};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FaultAt {
    AfterData, // 写完数据、sync_data 之前崩溃
    AfterSync, // sync_data 之后、rename 之前崩溃
    AfterRename, // rename 之后、sync_dir 之前崩溃
}

/// 带故障注入点的原子写复刻，仅用于演示崩溃时刻的各步状态。
fn atomic_write_with_fault(path: &Path, data: &[u8], fault: Option<FaultAt>) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name().unwrap().to_string_lossy(),
        std::process::id()
    ));
    let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp)?;

    f.write_all(data)?;
    if fault == Some(FaultAt::AfterData) {
        return Ok(()); // 模拟断电：留下临时文件，目标文件仍是旧版
    }
    f.sync_data()?;
    if fault == Some(FaultAt::AfterSync) {
        return Ok(()); // 数据已落盘的临时文件，但还没改名
    }
    drop(f);
    fs::rename(&tmp, path)?;
    if fault == Some(FaultAt::AfterRename) {
        return Ok(()); // 改名完成，目录项未同步
    }
    sync_dir(parent)?;
    Ok(())
}

fn target(path: &Path) -> String {
    match fs::read(path) {
        Ok(v) => String::from_utf8_lossy(&v).into_owned(),
        Err(_) => "<不存在>".into(),
    }
}

fn main() -> io::Result<()> {
    let dir = temp_dir().join("rio-example-10");
    fs::create_dir_all(&dir)?;
    let path: PathBuf = dir.join("state.bin");
    let old = b"OLD-COMPLETE".as_slice();
    let new = b"NEW-COMPLETE".as_slice();

    for fault in [FaultAt::AfterData, FaultAt::AfterSync, FaultAt::AfterRename] {
        // 每次先把目标复位到旧版本。
        atomic_write_with_fault(&path, old, None)?;
        atomic_write_with_fault(&path, new, Some(fault))?;

        let observed = target(&path);
        let valid = observed == "OLD-COMPLETE" || observed == "NEW-COMPLETE";
        println!("崩溃点 {fault:?}: 重启后目标内容 = {observed:?}，合法(旧或新) = {valid}");

        let leftovers = cleanup_stale(&dir, Duration::from_secs(0))?;
        println!("  启动清理残留 .tmp 文件: {leftovers} 个\n");
        assert!(valid, "出现中间态，提交不变量被破坏");
    }

    println!("结论：任意时刻中断，目标文件只会是完整旧版或完整新版。");
    println!("      目录项回滚这一项依赖真实文件系统，还需在目标设备上做断电演练。");
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}
