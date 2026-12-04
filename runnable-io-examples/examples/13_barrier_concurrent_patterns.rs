//! Barrier 正确并发写法，对应文章《栅栏用对了长什么样，四种并发写法拆解》。
//!
//! 运行：cargo run --example 13_barrier_concurrent_patterns
//! 依次演示：单一变量驱动 n、leader 一次性收尾、多轮按代对齐、wait 套超时。
//! 与 12_barrier_deadlock.rs 的死锁场景形成对照。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Barrier;

/// 场景一的骨架：n 由一个变量同时驱动 Barrier::new 和 spawn 上界。
fn spawn_workers(n: usize, barrier: Arc<Barrier>, counter: Arc<AtomicUsize>) -> Vec<tokio::task::JoinHandle<bool>> {
    (0..n)
        .map(|_| {
            let b = Arc::clone(&barrier);
            let c = Arc::clone(&counter);
            tokio::spawn(async move {
                let is_leader = b.wait().await.is_leader();
                c.fetch_add(1, Ordering::SeqCst);
                is_leader
            })
        })
        .collect()
}

#[tokio::main]
async fn main() {
    // ---------- 场景一：n 由单一变量驱动 ----------
    // new(workers) 与 spawn 上界都用 workers，重构时改一处即可。
    let workers = 4;
    let barrier_a = Arc::new(Barrier::new(workers));
    let counter_a = Arc::new(AtomicUsize::new(0));
    let handles_a = spawn_workers(workers, barrier_a, Arc::clone(&counter_a));
    let done = tokio::time::timeout(Duration::from_millis(300), async move {
        let mut leaders = 0;
        for h in handles_a {
            if h.await.unwrap() {
                leaders += 1;
            }
        }
        leaders
    })
    .await;
    match done {
        Ok(leaders) => println!(
            "A 单一变量驱动 n: new({workers}) / {workers} 任务全部放行，worker 完成 {}, leader 数 {}（应为 1）",
            counter_a.load(Ordering::SeqCst),
            leaders
        ),
        Err(_) => println!("A 单一变量驱动 n: 意外超时"),
    }

    // ---------- 场景二：leader 做一次性收尾 ----------
    // 每个 worker 到齐后都检查 is_leader，只有末一个到达者做汇总。
    let barrier_b = Arc::new(Barrier::new(3));
    let counter_b = Arc::new(AtomicUsize::new(0));
    let mut handles_b = Vec::new();
    let mut summary_lines = Vec::new();
    for i in 0..3 {
        let b = Arc::clone(&barrier_b);
        let c = Arc::clone(&counter_b);
        handles_b.push(tokio::spawn(async move {
            c.fetch_add(1, Ordering::SeqCst);
            let result = b.wait().await;
            (i, result.is_leader(), c.load(Ordering::SeqCst))
        }));
    }
    let results = tokio::time::timeout(Duration::from_millis(300), async move {
        let mut v = Vec::new();
        for h in handles_b {
            v.push(h.await.unwrap());
        }
        v
    })
    .await;
    match results {
        Ok(v) => {
            for (i, is_leader, seen) in v {
                if is_leader {
                    summary_lines.push(format!("worker {i} 是 leader，汇总看到 {seen} 人完成"));
                }
            }
            println!(
                "B leader 一次性收尾: 汇总次数 {}（应为 1） -> {}",
                summary_lines.len(),
                summary_lines.join("; ")
            );
        }
        Err(_) => println!("B leader 一次性收尾: 意外超时"),
    }

    // ---------- 场景三：多轮按代对齐 ----------
    // 三个 worker 都跑满 3 轮，wait 放在循环体第一行，不进条件分支。
    let phases = 3;
    let workers_c = 3;
    let barrier_c = Arc::new(Barrier::new(workers_c));
    let mut handles_c = Vec::new();
    for _ in 0..workers_c {
        let b = Arc::clone(&barrier_c);
        handles_c.push(tokio::spawn(async move {
            let mut seen = Vec::new();
            for phase in 0..phases {
                let is_leader = b.wait().await.is_leader();
                seen.push((phase, is_leader));
            }
            seen
        }));
    }
    let rounds = tokio::time::timeout(Duration::from_millis(300), async move {
        let mut all = Vec::new();
        for h in handles_c {
            all.push(h.await.unwrap());
        }
        all
    })
    .await;
    match rounds {
        Ok(all) => {
            let mut leaders_per_phase = vec![0usize; phases];
            for seen in &all {
                for &(phase, is_leader) in seen {
                    if is_leader {
                        leaders_per_phase[phase] += 1;
                    }
                }
            }
            println!(
                "C 多轮按代对齐: {} 轮 x {} worker，每代 leader 数 {:?}（应全为 1）",
                phases, workers_c, leaders_per_phase
            );
        }
        Err(_) => println!("C 多轮按代对齐: 意外超时"),
    }

    // ---------- 场景四：wait 套超时，把死锁变成可观测错误 ----------
    // 故意建一道凑不齐的栅栏，用 timeout 捕获，进程不会挂起。
    let barrier_d = Arc::new(Barrier::new(4));
    let b = Arc::clone(&barrier_d);
    let one = tokio::spawn(async move { b.wait().await.is_leader() });
    match tokio::time::timeout(Duration::from_millis(100), one).await {
        Ok(_) => println!("D 超时防护: 意外放行"),
        Err(_) => println!("D 超时防护: 100ms 内未放行，捕获为可观测错误而非无声挂起"),
    }

    println!("\n结论：栅栏用对了很普通，n 由单一变量驱动、leader 只做一次收尾、多轮按代对齐、wait 套超时。持牌等栅栏那一步才让它变死锁。");
}
