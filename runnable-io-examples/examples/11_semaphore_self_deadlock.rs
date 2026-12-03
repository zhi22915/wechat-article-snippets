//! 双层 acquire 自死锁复现，对应文章《40 个任务全卡住，我把 Semaphore 上了两道锁》。
//!
//! 运行：cargo run --example 11_semaphore_self_deadlock
//! 用 tokio::time::timeout 包住错误示范，确保进程不会真的永久挂起。
//! 依次演示：最小反例（1 permit + 1 任务）、并发反例（4 permit + 4 任务）、正确写法。

use std::env::temp_dir;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use rust_io_examples::DiskLimiter;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let dir = temp_dir();

    // ---------- 场景 A：最小反例，1 张 permit + 1 个任务 ----------
    // 外层 acquire 拿走唯一一张，write_durable 内部再 acquire 同一把锁。
    let limiter_a = Arc::new(DiskLimiter::new(1));
    let path_a: PathBuf = dir.join("rio-example-11-a.txt");
    let data_a = Arc::new(b"deadlock demo".to_vec());
    let (l, p, d) = (Arc::clone(&limiter_a), path_a.clone(), Arc::clone(&data_a));

    let case_a = tokio::time::timeout(Duration::from_millis(300), async move {
        let _outer = l.permits.acquire().await.unwrap();
        l.write_durable(&p, &d).await
    })
    .await;

    match case_a {
        Err(_) => println!("A 最小反例 (1 permit / 1 任务): 300ms 内未完成，死锁复现成功"),
        Ok(r) => println!("A 最小反例: 意外完成 {:?}", r),
    }

    // ---------- 场景 B：并发反例，4 张 permit + 4 个任务 ----------
    // 用 Barrier 保证 4 个任务都拿到外层 permit 之后，才一起进入内层 acquire。
    // 少了这道同步，多线程调度下任务会串行走完，反而看不出死锁。
    let limiter_b = Arc::new(DiskLimiter::new(4));
    let barrier = Arc::new(tokio::sync::Barrier::new(4));
    let mut handles = Vec::new();
    for i in 0..4 {
        let l = Arc::clone(&limiter_b);
        let b = Arc::clone(&barrier);
        let p = dir.join(format!("rio-example-11-b{i}.txt"));
        handles.push(tokio::spawn(async move {
            let _outer = l.permits.acquire().await.unwrap();
            b.wait().await; // 4 张 permit 全部被外层占住后，一起往下走
            l.write_durable(&p, format!("data-{i}").as_bytes()).await
        }));
    }
    let join_all = async move {
        for h in handles {
            let _ = h.await;
        }
    };
    match tokio::time::timeout(Duration::from_millis(300), join_all).await {
        Err(_) => println!("B 并发反例 (4 permit / 4 任务): 300ms 内全部卡住，死锁复现成功"),
        Ok(_) => println!("B 并发反例: 意外完成"),
    }

    // ---------- 场景 C：正确写法，只在库内 acquire 一次 ----------
    // 调用方直接 await write_durable，观测点放在 acquire 之后（库内部埋点）。
    let limiter_c = Arc::new(DiskLimiter::new(4));
    let mut handles = Vec::new();
    for i in 0..40 {
        let l = Arc::clone(&limiter_c);
        let dir = dir.clone();
        handles.push(tokio::spawn(async move {
            let p = dir.join(format!("rio-example-11-c{i}.txt"));
            let r = l.write_durable(&p, format!("data-{i}").as_bytes()).await;
            let _ = tokio::fs::remove_file(&p).await;
            r
        }));
    }
    match tokio::time::timeout(Duration::from_secs(10), async {
        for h in handles {
            h.await.unwrap()?;
        }
        Ok::<(), std::io::Error>(())
    })
    .await
    {
        Ok(Ok(())) => println!(
            "C 正确写法 (4 permit / 40 任务): 全部完成，实测峰值并发 {}（埋点在 acquire 之后）",
            limiter_c.peak()
        ),
        Ok(Err(e)) => return Err(e),
        Err(_) => println!("C 正确写法: 意外超时"),
    }

    let _ = tokio::fs::remove_file(&path_a).await;
    println!("\n结论：同一把 Semaphore 的 acquire 只能留一处。持有 permit 时 await 一个也会 acquire 的函数，就是自死锁。");
    Ok(())
}
