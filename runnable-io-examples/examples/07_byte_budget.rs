//! 第二篇示例三：按字节预算限流，大请求占更多 permit。
//!
//! 运行：cargo run --example 07_byte_budget
//! 演示点：1 KiB 与 100 KiB 的请求对磁盘压力不同，字节预算能区分它们；
//!         通过 available() 观测峰值在途字节不超过预算。

use std::env::temp_dir;
use std::path::PathBuf;
use std::sync::Arc;

use rust_io_examples::BudgetLimiter;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    const BUDGET: usize = 256 * 1024; // 256 KiB，示例里缩小便于观察

    let limiter = Arc::new(BudgetLimiter::new(BUDGET));
    let dir = temp_dir();

    // 尺寸差异很大的请求：有 1 KiB 也有 100 KiB。
    let sizes: Vec<usize> = vec![
        1024, 100 * 1024, 2 * 1024, 80 * 1024, 1024, 64 * 1024, 1024, 100 * 1024,
    ];

    // 采样任务：周期性读取剩余额度，推算峰值在途字节。
    let sampler = {
        let limiter = Arc::clone(&limiter);
        tokio::spawn(async move {
            let mut min_available = BUDGET;
            let mut samples = 0;
            while samples < 2000 {
                min_available = min_available.min(limiter.available());
                samples += 1;
                tokio::task::yield_now().await;
            }
            BUDGET - min_available
        })
    };

    let mut handles = Vec::new();
    for (i, size) in sizes.iter().enumerate() {
        let limiter = Arc::clone(&limiter);
        let dir = dir.clone();
        let size = *size;
        handles.push(tokio::spawn(async move {
            let path: PathBuf = dir.join(format!("rio-example-07-{i}.bin"));
            let r = limiter.write(&path, &vec![b'x'; size]).await;
            let _ = tokio::fs::remove_file(&path).await;
            r
        }));
    }

    for h in handles {
        h.await.unwrap()?;
    }
    let peak = sampler.await.unwrap();

    println!("预算总量: {BUDGET} 字节（相当于 {BUDGET} 个 permit，每字节一个）");
    println!("观测峰值在途字节: {peak}（<= 预算 {BUDGET}: {}）", peak <= BUDGET);
    println!("请求尺寸: {:?} 字节", sizes);
    println!("结论：大请求占更多预算，小请求可并行通过；并发数限不住真实磁盘压力，字节预算可以。");
    println!("注意：acquire_many 的参数是 u32，预算不能超过 Semaphore::MAX_PERMITS。");
    Ok(())
}
