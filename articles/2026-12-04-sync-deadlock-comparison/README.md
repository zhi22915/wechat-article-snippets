---
title: "两篇死锁一篇正确写法，三篇合一完整对照"
account: Rust 实战学习
author: Rust 实战学习
url: ""
link_status: draft
draft_media_id: wS5nJk4dlcYQ2QZBv8V21qC0vpU_enTvwCqOjUXt5yof6i-6RGT0WAEipC0l3lh8
push_title: "两篇死锁一篇正确写法，三篇合一完整对照"
published_at: 2026-12-04
collected_at: 2026-12-04
tags: [rust, tokio, semaphore, barrier, 死锁, 并发, 对照, 合集]
languages: [rust]
snippet_count: 7
code_status: as-is
runnable_example: runnable-io-examples/examples/14_sync_comparison.rs
related_article:
  - articles/2026-12-03-semaphore-double-acquire/README.md
  - articles/2026-12-03-barrier-deadlock/README.md
  - articles/2026-12-04-barrier-concurrent-patterns/README.md
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# 两篇死锁一篇正确写法，三篇合一完整对照

> 出处：微信公众号「Rust 实战学习」。状态：截至收录时仍在草稿箱，尚无正式链接。
> 草稿 media_id：`wS5nJk4dlcYQ2QZBv8V21qC0vpU_enTvwCqOjUXt5yof6i-6RGT0WAEipC0l3lh8`。

## 代码块清单

| 文件 | 说明 |
| --- | --- |
| `01-wrong-double-acquire.rs` | 错误示范：外层 acquire 后再调用内部也 acquire 的函数 |
| `02-inner-acquire.rs` | `write_durable` 内部已有的 acquire |
| `03-minimal-deadlock.rs` | 最小反例：1 permit + 1 任务照样死锁 |
| `04-barrier-count-mismatch.rs` | 参与方数量不符：`new(4)` 只有 3 个任务 wait |
| `05-hold-permit-wait-barrier.rs` | 持牌等栅栏：3 permit、4 任务形成闭环 |
| `06-single-variable-n.rs` | 正确写法：n 由单一变量驱动 new 与 spawn 上界 |
| `07-timeout-wrap-wait.rs` | 用 timeout 包住 wait，把死锁变成可观测错误 |

完整可运行版本见 [`runnable-io-examples/examples/14_sync_comparison.rs`](../../runnable-io-examples/examples/14_sync_comparison.rs)，三种形态跑在同一个进程里，`cargo run --example 14_sync_comparison` 可直接运行并输出并排对照表。

## 三篇合集关系

本篇是三篇的收官合集，与三篇原稿双向互链：

- [双层 acquire 死锁](../2026-12-03-semaphore-double-acquire/README.md)：一个任务自己等自己
- [Barrier 死锁](../2026-12-03-barrier-deadlock/README.md)：一组任务互相形成环
- [Barrier 正确写法](../2026-12-04-barrier-concurrent-patterns/README.md)：四条写法拆解

文末的七维总表把三种形态并排，落点是共同病根：等待时手里攥着别人要用的资源，等一个必须由自己先放手才能成立的条件。
