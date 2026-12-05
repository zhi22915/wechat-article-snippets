---
title: "3 个任务等第 4 个人，Barrier 死锁拆解"
account: Rust 实战学习
author: Rust 实战学习
url: "https://mp.weixin.qq.com/s/ZRfwCKqCLWQNmZ0QRKEYtQ"
link_status: published
draft_media_id: wS5nJk4dlcYQ2QZBv8V21kKdLc19awLwxICxi1kFB63GjeCQpqGBbdTSW24iUJwT
push_title: "3 个任务等第 4 个人，Barrier 死锁拆解"
published_at: 2026-12-03
collected_at: 2026-12-03
tags: [rust, tokio, barrier, 死锁, 同步, 背压]
languages: [rust]
snippet_count: 4
code_status: as-is
runnable_example: runnable-io-examples/examples/12_barrier_deadlock.rs
related_article: articles/2026-12-03-semaphore-double-acquire/README.md
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# 3 个任务等第 4 个人，Barrier 死锁拆解

> 出处：微信公众号「Rust 实战学习」。正式发布链接：[Tokio 3 个任务等第 4 个人，Barrier 死锁拆解](https://mp.weixin.qq.com/s/ZRfwCKqCLWQNmZ0QRKEYtQ)。
> 草稿 media_id：`wS5nJk4dlcYQ2QZBv8V21kKdLc19awLwxICxi1kFB63GjeCQpqGBbdTSW24iUJwT`。

## 代码块清单

| 文件 | 说明 |
| --- | --- |
| `01-barrier-count-mismatch.rs` | 参与方数量对不上：`new(4)` 只有 3 个任务 wait |
| `02-hold-permit-wait-barrier.rs` | 持牌等栅栏：3 permit、4 任务形成闭环 |
| `03-generation-mismatch.rs` | 循环代际错位：A 等 3 次，B 等 2 次 |
| `04-timeout-wrap-wait.rs` | 用 timeout 包住 wait，把死锁变成可观测错误 |

完整可运行版本见 [`runnable-io-examples/examples/12_barrier_deadlock.rs`](../../runnable-io-examples/examples/12_barrier_deadlock.rs)，五个场景（数量不符、持牌等栅栏、代际错位、正确写法、超时防护）全部用 timeout 保护，`cargo run --example 12_barrier_deadlock` 可直接运行。

原文与双层 acquire 死锁做了对照表，配套文章见 [`2026-12-03-semaphore-double-acquire`](../2026-12-03-semaphore-double-acquire/README.md)。
