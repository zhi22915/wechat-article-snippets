//! 第二篇示例二：Semaphore 限并发，把超额请求挡在异步层。
//!
//! 运行：cargo run --example 06_semaphore_limiter
//! 演示点：permit 数就是进入磁盘 IO 的并发上限，峰值由库内部埋点统计。
//! 反面教材：不要在外部再 acquire 一次同一把 Semaphore —— write_durable
//!           内部已经 acquire，重复获取会把自己占满导致死锁。

use std::env::temp_dir;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rust_io_examples::DiskLimiter;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    const PERMITS: usize = 4;
    const TASKS: usize = 40;

    let limiter = Arc::new(DiskLimiter::new(PERMITS));
    let dir = temp_dir();

    let mut handles = Vec::new();
    for i in 0..TASKS {
        let limiter = Arc::clone(&limiter);
        let dir = dir.clone();
        handles.push(tokio::spawn(async move {
            // 40 个任务同时提交，但只有 4 个能拿到 permit 进入磁盘 IO。
            tokio::time::sleep(Duration::from_millis(5)).await; // 拉长在途时间便于观察
            let path: PathBuf = dir.join(format!("rio-example-06-{i}.txt"));
            let r = limiter.write_durable(&path, format!("data-{i}").as_bytes()).await;
            let _ = tokio::fs::remove_file(&path).await;
            r
        }));
    }

    for h in handles {
        h.await.unwrap()?;
    }

    println!("提交任务数: {TASKS}，permit 数: {PERMITS}");
    println!("实测峰值并发: {}（库内部在 acquire 之后埋点）", limiter.peak());
    println!("当前活跃并发: {}", limiter.active());
    println!("结论：permit 数就是进入阻塞池的上限，超出部分在异步层排队，不占线程。");

    // 降级路径：try_acquire 满了立即返回错误。
    let lite = DiskLimiter::new(1);
    let p1 = lite.permits.clone().try_acquire_owned().unwrap();
    match lite.permits.clone().try_acquire_owned() {
        Ok(_) => println!("意外：第二个 permit 也拿到了"),
        Err(_) => println!("try_acquire 满时返回错误 -> 可直接回 503（WouldBlock 降级）"),
    }
    drop(p1);
    Ok(())
}
