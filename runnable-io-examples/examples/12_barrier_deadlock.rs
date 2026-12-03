//! 同步栅栏死锁复现，对应文章《3 个任务等第 4 个人，Barrier 死锁拆解》。
//!
//! 运行：cargo run --example 12_barrier_deadlock
//! 每个场景都用 tokio::time::timeout 包住，确保进程不会真的永久挂起。
//! 依次演示：参与方数量不符、持牌等栅栏、循环代际错位、正确写法与超时防护。

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Barrier, Semaphore};

#[tokio::main]
async fn main() {
    // ---------- 场景 A：参与方数量对不上 ----------
    // Barrier::new(4) 只有 3 个任务调用 wait，末一个永远不来。
    let barrier_a = Arc::new(Barrier::new(4));
    let mut handles = Vec::new();
    for _ in 0..3 {
        let b = Arc::clone(&barrier_a);
        handles.push(tokio::spawn(async move { b.wait().await }));
    }
    let case_a = tokio::time::timeout(Duration::from_millis(300), async move {
        for h in handles {
            h.await.unwrap();
        }
    })
    .await;
    match case_a {
        Err(_) => println!("A 数量不符 (new(4) / 3 个任务): 300ms 内未放行，死锁复现成功"),
        Ok(_) => println!("A 数量不符: 意外放行"),
    }

    // ---------- 场景 B：持牌等栅栏 ----------
    // 3 张 permit、4 个任务，每个任务先拿 permit 再到栅栏汇合。
    // 3 个拿到牌的在栅栏前等第 4 个，第 4 个卡在 acquire，闭环。
    let sem = Arc::new(Semaphore::new(3));
    let barrier_b = Arc::new(Barrier::new(4));
    let mut handles = Vec::new();
    for _ in 0..4 {
        let (s, b) = (Arc::clone(&sem), Arc::clone(&barrier_b));
        handles.push(tokio::spawn(async move {
            let _permit = s.acquire().await.unwrap();
            b.wait().await;
        }));
    }
    let case_b = tokio::time::timeout(Duration::from_millis(300), async move {
        for h in handles {
            h.await.unwrap();
        }
    })
    .await;
    match case_b {
        Err(_) => println!("B 持牌等栅栏 (3 permit / 4 任务): 300ms 内未放行，死锁复现成功"),
        Ok(_) => println!("B 持牌等栅栏: 意外放行"),
    }

    // ---------- 场景 C：循环里的代际错位 ----------
    // 同一道 new(2) 的栅栏，任务 A 等 3 次，任务 B 等 2 次。
    // 前两代正常放行，第 3 代只有 A 到达，永久等待。
    let barrier_c = Arc::new(Barrier::new(2));
    let b1 = Arc::clone(&barrier_c);
    let a = tokio::spawn(async move {
        for _ in 0..3 {
            b1.wait().await;
        }
    });
    let b2 = Arc::clone(&barrier_c);
    let b = tokio::spawn(async move {
        for _ in 0..2 {
            b2.wait().await;
        }
    });
    let case_c = tokio::time::timeout(Duration::from_millis(300), async move {
        let _ = a.await;
        let _ = b.await;
    })
    .await;
    match case_c {
        Err(_) => println!("C 代际错位 (A 等 3 次 / B 等 2 次): 第 3 代卡住，死锁复现成功"),
        Ok(_) => println!("C 代际错位: 意外放行"),
    }

    // ---------- 场景 D：正确写法，参与方对齐 ----------
    let barrier_d = Arc::new(Barrier::new(4));
    let mut handles = Vec::new();
    for _ in 0..4 {
        let bd = Arc::clone(&barrier_d);
        handles.push(tokio::spawn(async move { bd.wait().await.is_leader() }));
    }
    let leaders = tokio::time::timeout(Duration::from_millis(300), async move {
        let mut v = Vec::new();
        for h in handles {
            v.push(h.await.unwrap());
        }
        v
    })
    .await;
    match leaders {
        Ok(v) => println!(
            "D 正确写法 (new(4) / 4 任务): 全部放行，leader 数 {}（应为 1）",
            v.iter().filter(|&&x| x).count()
        ),
        Err(_) => println!("D 正确写法: 意外超时"),
    }

    // ---------- 场景 E：超时把死锁变成可观测错误 ----------
    let barrier_e = Arc::new(Barrier::new(3));
    let be = Arc::clone(&barrier_e);
    let one = tokio::spawn(async move { be.wait().await });
    match tokio::time::timeout(Duration::from_millis(100), one).await {
        Err(_) => println!("E 超时防护: 捕获死锁，输出可观测错误而非无声挂起"),
        Ok(_) => println!("E 超时防护: 意外放行"),
    }

    println!("\n结论：栅栏死锁是一组任务互相形成环。持有资源等栅栏、参与方数量不符、循环错代，都让某个条件永远无法成立。");
}
