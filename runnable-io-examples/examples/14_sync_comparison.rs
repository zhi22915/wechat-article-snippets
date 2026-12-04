//! 三篇合一的形态对照，对应文章《两篇死锁一篇正确写法，三篇合一完整对照》。
//!
//! 运行：cargo run --example 14_sync_comparison
//! 把双层 acquire 死锁、Barrier 死锁、Barrier 正确写法跑在同一个进程里，
//! 每个场景用 timeout 保护，最后输出并排对照表。进程不会真的挂起。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Barrier, Semaphore};

/// 模拟内部已有一把 acquire 的函数，对应文章里的 write_durable。
async fn write_durable(sem: &Semaphore, path: &str) -> String {
    let _permit = sem.acquire().await.expect("Semaphore 未关闭");
    format!("{path} written")
}

#[tokio::main]
async fn main() {
    println!("=== 三形态并排实测 ===\n");

    // ---------- 形态一：双层 acquire 自死锁 ----------
    // 1 张 permit，外层拿走后调用内部还要 acquire 的函数。
    let sem_a = Arc::new(Semaphore::new(1));
    let s = Arc::clone(&sem_a);
    let case_a = tokio::time::timeout(Duration::from_millis(200), async move {
        let _outer = s.acquire().await.unwrap();
        write_durable(&s, "a.txt").await
    })
    .await;
    let a_result = match case_a {
        Err(_) => "死锁：200ms 内未完成，1 permit / 1 任务自己等自己",
        Ok(_) => "意外完成",
    };
    println!("[双层 acquire] {a_result}");

    // ---------- 形态二：持牌等栅栏 ----------
    // 3 张 permit、4 个任务，拿到牌的在栅栏前等第 4 个，第 4 个卡在 acquire。
    let sem_b = Arc::new(Semaphore::new(3));
    let barrier_b = Arc::new(Barrier::new(4));
    let mut handles_b = Vec::new();
    for _ in 0..4 {
        let (s, b) = (Arc::clone(&sem_b), Arc::clone(&barrier_b));
        handles_b.push(tokio::spawn(async move {
            let _permit = s.acquire().await.unwrap();
            b.wait().await;
        }));
    }
    let case_b = tokio::time::timeout(Duration::from_millis(200), async move {
        for h in handles_b {
            h.await.unwrap();
        }
    })
    .await;
    let b_result = match case_b {
        Err(_) => "死锁：200ms 内未放行，3 permit / 4 任务互相形成环",
        Ok(_) => "意外放行",
    };
    println!("[Barrier 死锁] {b_result}");

    // ---------- 形态三：Barrier 正确写法 ----------
    // n 由单一变量驱动，leader 只做一次收尾，wait 套超时，全程不持牌。
    let workers = 4;
    let barrier_c = Arc::new(Barrier::new(workers));
    let counter_c = Arc::new(AtomicUsize::new(0));
    let mut handles_c = Vec::new();
    for _ in 0..workers {
        let b = Arc::clone(&barrier_c);
        let c = Arc::clone(&counter_c);
        handles_c.push(tokio::spawn(async move {
            let is_leader = match tokio::time::timeout(Duration::from_millis(200), b.wait()).await {
                Ok(result) => result.is_leader(),
                Err(_) => false,
            };
            c.fetch_add(1, Ordering::SeqCst);
            is_leader
        }));
    }
    let case_c = tokio::time::timeout(Duration::from_millis(300), async move {
        let mut leaders = 0;
        for h in handles_c {
            if h.await.unwrap() {
                leaders += 1;
            }
        }
        leaders
    })
    .await;
    match case_c {
        Ok(leaders) => println!(
            "[Barrier 正确] 放行：new({workers}) / {workers} 任务，完成 {}, leader 数 {}（应为 1）",
            counter_c.load(Ordering::SeqCst),
            leaders
        ),
        Err(_) => println!("[Barrier 正确] 意外超时"),
    }

    // ---------- 并排对照 ----------
    println!("\n{}", "=".repeat(64));
    println!("{:<18}{:<26}{:<26}", "维度", "双层 acquire", "Barrier 死锁 / 正确写法");
    println!("{}", "-".repeat(64));
    println!("{:<18}{:<26}{:<26}", "等待对象", "同一把锁的第二张 permit", "尚未到齐的其他任务");
    println!("{:<18}{:<26}{:<26}", "等待时持有", "同一把 Semaphore 的牌", "死锁时持牌，正确时为空手");
    println!("{:<18}{:<26}{:<26}", "最少参与者", "1 个任务", "2 个以上任务");
    println!("{:<18}{:<26}{:<26}", "兜底手段", "try_acquire 降级", "timeout 包 wait");
    println!("{}", "=".repeat(64));
    println!("\n结论：病根只有一条。等待时手里攥着别人要用的资源，等一个必须由自己先放手才能成立的条件，环就闭上。");
}
