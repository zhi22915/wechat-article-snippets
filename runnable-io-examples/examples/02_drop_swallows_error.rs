//! 第一篇示例二：复现 BufWriter::Drop 吞错误，并演示 into_inner 如何接住。
//!
//! 运行：cargo run --example 02_drop_swallows_error
//! 用一个"底层写失败"的 Writer 模拟磁盘满，避免真把磁盘写爆。
//! 注意：BufWriter::flush_buf 只会调底层 write，不会调底层 flush。

use std::io::{self, BufWriter, Write};

/// 底层 writer：数据不接收，直接返回 StorageFull，模拟磁盘满。
struct FailingWrite;

impl Write for FailingWrite {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::StorageFull, "模拟磁盘满"))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn main() {
    let payload = b"payload that must reach disk";

    // A. 只靠 Drop：写函数返回 Ok，错误被静默吞掉。
    let swallow = |data: &[u8]| -> io::Result<()> {
        let mut w = BufWriter::new(FailingWrite);
        w.write_all(data)?; // 数据先进 8 KiB 缓冲，不触发底层 write
        // 不 flush、不 into_inner，直接返回 —— Drop 里 flush_buf 失败被忽略
        Ok(())
    };
    println!("A 仅依赖 Drop: 返回 {:?}（错误被吞，调用方误以为成功）", swallow(payload));

    // B. 显式 flush：flush -> flush_buf -> 底层 write 失败，错误被捕获。
    let mut w = BufWriter::new(FailingWrite);
    w.write_all(payload).unwrap();
    let b = w.flush();
    println!("B 显式 flush : 返回 {:?}", b.err().map(|e| e.kind()));

    // C. into_inner：接住 IntoInnerError，能拿到原始错误与未写出的数据。
    let mut w = BufWriter::new(FailingWrite);
    w.write_all(payload).unwrap();
    match w.into_inner() {
        Ok(_) => println!("C into_inner : 意外成功"),
        Err(e) => println!(
            "C into_inner : 捕获 {:?}，缓冲里未写出 {} 字节",
            e.error().kind(),
            e.into_inner().buffer().len()
        ),
    }
    println!("\n结论：需要持久化的路径必须显式 flush + into_inner，不能把收尾交给 Drop。");
}
