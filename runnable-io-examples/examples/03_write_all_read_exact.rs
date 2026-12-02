//! 第一篇示例三：write_all 的部分写语义 + read_exact 的 UnexpectedEof。
//!
//! 运行：cargo run --example 03_write_all_read_exact

use std::io::{self, Read, Write};

/// 每次只接受 1 字节的 Writer，逼出 write 的部分写行为。
struct OneByteSink {
    got: Vec<u8>,
}

impl Write for OneByteSink {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        self.got.push(buf[0]);
        Ok(1) // 只写 1 字节，返回的 n < buf.len()
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn main() {
    // A. 单次 write 会部分写：直接拿返回值当"写完"就会截断。
    let data = b"hello world";
    let mut sink = OneByteSink { got: Vec::new() };
    let n = sink.write(data).unwrap();
    println!("A 单次 write: 输入 {} 字节，返回 Ok({n})，实际收到 {} 字节", data.len(), sink.got.len());

    // B. write_all 内部循环，直到全部写完。
    let mut sink = OneByteSink { got: Vec::new() };
    sink.write_all(data).unwrap();
    println!("B write_all : 实际收到 {} 字节，内容一致={}", sink.got.len(), sink.got == data);

    // C. read_exact 遇到提前 EOF 返回 UnexpectedEof。
    let short = b"AB"; // 想读 4 字节，但只有 2 字节
    let mut buf = [0u8; 4];
    let mut cursor = io::Cursor::new(short);
    let r = cursor.read_exact(&mut buf);
    println!("C read_exact: 返回 {:?}", r.err().map(|e| e.kind()));
    println!("  文档明确 buf 内容 unspecified，此时不可依据 {buf:?} 做任何判断。");

    // D. 对照：read 允许短读且前 n 字节有效。
    let mut cursor = io::Cursor::new(short);
    let mut buf2 = [0u8; 4];
    let n = cursor.read(&mut buf2).unwrap();
    println!("D read      : 返回 Ok({n})，前 {n} 字节有效 -> {:?}", &buf2[..n]);
}
