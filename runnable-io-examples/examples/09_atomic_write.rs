//! 第三篇示例一：完整原子写模板 + 并发读写中间态不变量测试。
//!
//! 运行：cargo run --example 09_atomic_write
//! 演示点：读者永远只会看到 AAAA 或 BBBB，绝不会看到半截内容或空文件。

use std::env::temp_dir;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use rust_io_examples::atomic_write;

fn main() -> std::io::Result<()> {
    let dir = temp_dir().join("rio-example-09");
    fs::create_dir_all(&dir)?;
    let path: PathBuf = dir.join("config.bin");

    // 先写一个旧版本。
    atomic_write(&path, b"AAAA")?;
    let stop = Arc::new(AtomicBool::new(false));
    let bad = Arc::new(AtomicUsize::new(0));
    let reads = Arc::new(AtomicUsize::new(0));

    // 写线程：反复在 AAAA 与 BBBB 之间原子替换。
    let writer = {
        let path = path.clone();
        let stop = Arc::clone(&stop);
        thread::spawn(move || -> std::io::Result<()> {
            let mut i = 0u8;
            while !stop.load(Ordering::Relaxed) {
                let data = if i % 2 == 0 { b"AAAA".as_slice() } else { b"BBBB".as_slice() };
                atomic_write(&path, data)?;
                i = i.wrapping_add(1);
            }
            Ok(())
        })
    };

    // 读线程：不停读，断言每次都是完整的旧版或新版。
    let reader = {
        let path = path.clone();
        let stop = Arc::clone(&stop);
        let bad = Arc::clone(&bad);
        let reads = Arc::clone(&reads);
        thread::spawn(move || -> std::io::Result<()> {
            while !stop.load(Ordering::Relaxed) {
                match fs::read(&path) {
                    Ok(ref v) if v == b"AAAA" || v == b"BBBB" => {}
                    _ => {
                        bad.fetch_add(1, Ordering::Relaxed);
                    }
                }
                reads.fetch_add(1, Ordering::Relaxed);
            }
            Ok(())
        })
    };

    thread::sleep(Duration::from_millis(800));
    stop.store(true, Ordering::Relaxed);
    writer.join().unwrap()?;
    reader.join().unwrap()?;

    let total = reads.load(Ordering::SeqCst);
    let violations = bad.load(Ordering::SeqCst);
    println!("并发读取次数: {total}");
    println!("读到中间态/空文件/名字消失的次数: {violations}");
    println!("不变量成立: {}", violations == 0);
    println!("\n四步提交: 写临时文件 -> sync_data -> rename -> sync_all 目录；");
    println!("临时文件与目标同目录、create_new 唯一命名、失败尽力清理。");

    let _ = fs::remove_dir_all(&dir);
    if violations > 0 {
        return Err(std::io::Error::other("并发读写不变量被破坏"));
    }
    Ok(())
}
