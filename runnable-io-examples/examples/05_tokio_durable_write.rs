//! 第二篇示例一：tokio::fs 的 durable_write + 自定义阻塞池容量。
//!
//! 运行：cargo run --example 05_tokio_durable_write
//! 演示点：sync_all 内部先 complete_inflight，再 asyncify 到阻塞池。

use std::env::temp_dir;
use std::path::PathBuf;

#[tokio::main(flavor = "multi_thread", worker_threads = 4)]
async fn main() -> std::io::Result<()> {
    println!("提示：生产环境可用 Builder.max_blocking_threads(64) 覆盖默认 512。");
    println!("      本例用 #[tokio::main] 启动，重点演示 sync_all 的顺序保证。\n");

    let path: PathBuf = temp_dir().join("rio-example-05.txt");
    let data = b"durable payload: write -> sync_all";

    rust_io_examples::tokio_durable_write(&path, data).await?;

    let got = tokio::fs::read(&path).await?;
    println!("写入后读回: {} 字节，内容一致 = {}", got.len(), got == data);
    println!("顺序保证: write_all().await 返回后再 sync_all().await，");
    println!("          tokio 替你等了在途写，自己包 spawn_blocking 会破坏它。");

    let _ = tokio::fs::remove_file(&path).await;
    Ok(())
}
