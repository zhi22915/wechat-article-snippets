//! 第二篇示例四：mpsc 写队列 + 独立 worker 线程攒批。
//!
//! 运行：cargo run --example 08_write_queue
//! 演示点：常驻 worker 用 thread::spawn；请求通过 oneshot 拿到结果。

use std::env::temp_dir;
use std::io;

use rust_io_examples::{start_writer, WriteReq};

#[tokio::main]
async fn main() -> io::Result<()> {
    const N: usize = 20;

    // mpsc channel，容量 64。
    let (tx, rx) = tokio::sync::mpsc::channel::<WriteReq>(64);
    let worker = start_writer(rx); // 独立线程，长期驻留

    let dir = temp_dir();
    let mut acks = Vec::new();
    for i in 0..N {
        let (done, ack) = tokio::sync::oneshot::channel();
        let req = WriteReq {
            path: dir.join(format!("rio-example-08-{i}.txt")),
            data: format!("batch item {i}").into_bytes(),
            done,
        };
        tx.send(req).await.expect("worker 仍在运行");
        acks.push((i, ack));
    }
    drop(tx); // 关闭发送端，worker 处理完后退出

    let mut ok = 0;
    for (i, ack) in acks {
        match ack.await {
            Ok(Ok(())) => ok += 1,
            other => println!("第 {i} 个请求异常: {other:?}"),
        }
    }
    worker.join().expect("worker 线程未 panic");

    println!("攒批写入请求数: {N}，成功确认: {ok}");
    println!("每个请求通过 oneshot 拿到落盘结果，worker 用 thread::spawn 常驻，");
    println!("不占用 tokio 阻塞池的短任务周转配额。");

    for i in 0..N {
        let _ = tokio::fs::remove_file(dir.join(format!("rio-example-08-{i}.txt"))).await;
    }
    Ok(())
}
