//! 第一篇示例一：无缓冲 vs BufWriter 的系统调用次数对比。
//!
//! 运行：cargo run --example 01_buffered_write
//! 可配合 strace -c -e trace=write 观察 write 次数差异（macOS 用 dtruss）。

use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

// 一个会把每次底层 write 计数的 Writer，模拟"系统调用次数"。
struct CountingSink {
    calls: usize,
    bytes: usize,
}

impl Write for CountingSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.calls += 1;
        self.bytes += buf.len();
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn main() -> io::Result<()> {
    let records: Vec<String> = (0..10_000).map(|i| format!("record,{i:06},payload")).collect();

    // A. 直接对 File/Writer 逐条写：每条记录一次 write
    let mut raw = CountingSink { calls: 0, bytes: 0 };
    for r in &records {
        raw.write_all(r.as_bytes())?;
        raw.write_all(b"\n")?;
    }

    // B. 包一层 64 KiB BufWriter：底层 write 次数骤降
    let mut buffered = BufWriter::with_capacity(64 * 1024, CountingSink { calls: 0, bytes: 0 });
    for r in &records {
        writeln!(buffered, "{r}")?;
    }
    buffered.flush()?;
    let sink = buffered.into_inner().map_err(|e| e.into_error())?;

    println!("记录数: {}", records.len());
    println!("无缓冲底层 write 次数: {} (每条 2 次)", raw.calls);
    println!("BufWriter 底层 write 次数: {}", sink.calls);
    println!("两者字节数一致: {} == {} -> {}", raw.bytes, sink.bytes, raw.bytes == sink.bytes);

    // 落到真实文件，用文章里的正确收尾函数，并核对行数。
    let path = PathBuf::from(std::env::temp_dir()).join("rio-example-01.csv");
    rust_io_examples::write_records(&path, &records)?;
    let content = std::fs::read_to_string(&path)?;
    println!("真实文件写入行数: {}（预期 {}）", content.lines().count(), records.len());
    let _ = std::fs::remove_file(&path);
    Ok(())
}
