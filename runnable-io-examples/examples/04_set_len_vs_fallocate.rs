//! 第一篇示例四：set_len 造稀疏文件 vs preallocate 真正占块。
//!
//! 运行：cargo run --example 04_set_len_vs_fallocate
//! 之后可用 `du -h` / `ls -ls` 观察两个文件的实际占用差异。

use std::env::temp_dir;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

#[cfg(unix)]
fn allocated_blocks(path: &PathBuf) -> u64 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(path).map(|m| m.blocks()).unwrap_or(0)
}

#[cfg(not(unix))]
fn allocated_blocks(_path: &PathBuf) -> u64 {
    0
}

fn main() -> std::io::Result<()> {
    let size: u64 = 64 * 1024 * 1024; // 64 MiB
    let sparse = temp_dir().join("rio-example-sparse.bin");
    let fat = temp_dir().join("rio-example-prealloc.bin");

    // A. set_len 只改 inode 长度，中间是空洞。
    let f = File::create(&sparse)?;
    f.set_len(size)?;
    let sparse_blocks = allocated_blocks(&sparse);
    println!("A set_len({} MiB): 逻辑长度 {} 字节，实际占用 {} 个 512B 块", size / 1024 / 1024,
        std::fs::metadata(&sparse)?.len(), sparse_blocks);

    // B. preallocate 真正分配块（Linux posix_fallocate / macOS F_PREALLOCATE）。
    let f = File::create(&fat)?;
    rust_io_examples::preallocate(&f, size)?;
    let fat_blocks = allocated_blocks(&fat);
    println!("B preallocate   : 逻辑长度 {} 字节，实际占用 {} 个 512B 块",
        std::fs::metadata(&fat)?.len(), fat_blocks);

    // C. 复现"缩小文件后光标不回退"的坑。
    let mut f = File::create(temp_dir().join("rio-example-shrink.bin"))?;
    f.write_all(b"0123456789")?;
    f.set_len(4)?; // 缩到 4 字节，光标仍停在 10
    f.write_all(b"XY")?; // 从偏移 10 继续写，中间长出空洞
    let len = f.metadata()?.len();
    println!("C 缩小后不 seek 直接写: 文件长度变成 {len} 字节（10 与 12 间出现空洞）");

    let _ = std::fs::remove_file(&sparse);
    let _ = std::fs::remove_file(&fat);
    let _ = std::fs::remove_file(temp_dir().join("rio-example-shrink.bin"));
    println!("\n结论：set_len 只改长度不占块；需要预留空间必须用平台预分配接口。");
    Ok(())
}
