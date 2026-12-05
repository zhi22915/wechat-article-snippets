---
title: "40 个任务全卡住，我把 Semaphore 上了两道锁"
account: Rust 实战学习
author: Rust 实战学习
url: "https://mp.weixin.qq.com/s/k9zLAswaYpxUmCnBjggIRw"
link_status: published
draft_media_id: wS5nJk4dlcYQ2QZBv8V21m-EwvL_Hd2XwlF2pG1C7d4q-GIMtXtlF9Q4c29d2aP1
push_title: "40 个任务全卡住，我把 Semaphore 上了两道锁"
published_at: 2026-12-03
collected_at: 2026-12-03
tags: [rust, tokio, semaphore, 死锁, 背压, 可观测]
languages: [rust]
snippet_count: 5
code_status: as-is
runnable_example: runnable-io-examples/examples/11_semaphore_self_deadlock.rs
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# 40 个任务全卡住，我把 Semaphore 上了两道锁

> 出处：微信公众号「Rust 实战学习」。正式发布链接：[Rust 40 个任务全卡住，我把 Semaphore 上了两道锁](https://mp.weixin.qq.com/s/k9zLAswaYpxUmCnBjggIRw)。
> 草稿 media_id：`wS5nJk4dlcYQ2QZBv8V21m-EwvL_Hd2XwlF2pG1C7d4q-GIMtXtlF9Q4c29d2aP1`。

## 代码块清单

| 文件 | 说明 |
| --- | --- |
| `01-wrong-double-acquire.rs` | 错误示范：外层 acquire 后再调用内部也 acquire 的函数 |
| `02-write-durable-inner.rs` | `DiskLimiter::write_durable` 内部已有的 acquire |
| `03-minimal-deadlock.rs` | 最小反例：1 permit + 1 任务照样死锁 |
| `04-timeout-repro.rs` | 用 `tokio::time::timeout` 安全复现死锁 |
| `05-correct-instrumentation.rs` | 正确写法：观测点放在 acquire 之后 |

这 5 段是文章里的说明性片段。完整可运行版本见 [`runnable-io-examples/examples/11_semaphore_self_deadlock.rs`](../../runnable-io-examples/examples/11_semaphore_self_deadlock.rs)，含 1 permit 最小反例、4 permit 并发反例、40 任务正确写法三个场景，`cargo run --example 11_semaphore_self_deadlock` 可直接运行。
