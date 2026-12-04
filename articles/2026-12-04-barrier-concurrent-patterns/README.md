---
title: "栅栏用对了长什么样，四种并发写法拆解"
account: Rust 实战学习
author: Rust 实战学习
url: ""
link_status: draft
draft_media_id: wS5nJk4dlcYQ2QZBv8V21vcTqGwz3rRAaA2659EBZ0kyzfrd_0uGzluUix1H2c6h
push_title: "栅栏用对了长什么样，四种并发写法拆解"
published_at: 2026-12-04
collected_at: 2026-12-04
tags: [rust, tokio, barrier, 并发, 同步, 死锁, 对照]
languages: [rust]
snippet_count: 4
code_status: as-is
runnable_example: runnable-io-examples/examples/13_barrier_concurrent_patterns.rs
related_article:
  - articles/2026-12-03-barrier-deadlock/README.md
  - articles/2026-12-03-semaphore-double-acquire/README.md
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# 栅栏用对了长什么样，四种并发写法拆解

> 出处：微信公众号「Rust 实战学习」。状态：截至收录时仍在草稿箱，尚无正式链接。
> 草稿 media_id：`wS5nJk4dlcYQ2QZBv8V21vcTqGwz3rRAaA2659EBZ0kyzfrd_0uGzluUix1H2c6h`。

## 代码块清单

| 文件 | 说明 |
| --- | --- |
| `01-single-variable-n.rs` | n 由单一变量同时驱动 Barrier::new 与 spawn 上界 |
| `02-leader-one-shot.rs` | is_leader 只做一次性的汇总收尾 |
| `03-phases-aligned.rs` | 多轮同步按代对齐，wait 放循环体第一行 |
| `04-timeout-wrap-wait.rs` | 用 timeout 包住 wait，把死锁变成可观测错误 |

完整可运行版本见 [`runnable-io-examples/examples/13_barrier_concurrent_patterns.rs`](../../runnable-io-examples/examples/13_barrier_concurrent_patterns.rs)，四个场景全部实机跑通，`cargo run --example 13_barrier_concurrent_patterns` 可直接运行。

这篇是三篇对比系列的收官，与两篇死锁文章互链：

- [双层 acquire 死锁](../2026-12-03-semaphore-double-acquire/README.md)：一个任务自己等自己
- [同步栅栏死锁](../2026-12-03-barrier-deadlock/README.md)：一组任务互相形成环

文末的对照表把三种形态放在同一张表里，落点是共同病根：等一个必须由自己先放手才能成立的条件。
