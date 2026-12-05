---
title: "Rust 异步落盘与背压，tokio 阻塞池的容量账"
account: Rust 实战学习
author: Rust 实战学习
url: "https://mp.weixin.qq.com/s/K5YaPA6csZ3Bm1n_YjXWPg"
link_status: published
draft_media_id: wS5nJk4dlcYQ2QZBv8V21g6TLBEHkQ80RvrsDlPKibMt8VS1Knj9tXXje1dhdx4-
push_title: "P99 从 20 毫秒涨到 4 秒，tokio 阻塞池的容量账"
published_at: 2026-12-01
collected_at: 2026-12-02
tags: [rust, tokio, 异步, 背压, fsync]
languages: [rust, text]
snippet_count: 16
code_status: as-is
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# Rust 异步落盘与背压，tokio 阻塞池的容量账

> 出处：微信公众号「Rust 实战学习」，`P99 从 20 毫秒涨到 4 秒，tokio 阻塞池的容量账`。
> 状态：文章截至收录时仍在草稿箱，**尚无 mp.weixin.qq.com 正式链接**。
> 草稿 media_id：`wS5nJk4dlcYQ2QZBv8V21g6TLBEHkQ80RvrsDlPKibMt8VS1Knj9tXXje1dhdx4-`。发布后请补齐 `url` 字段并把 `link_status` 改为 `published`。

## 代码块清单

| 文件 | 原文小节 | 行数 |
| --- | --- | --- |
| `01-asyncify.rs` | 一、tokio::fs 的真相，每次操作都去阻塞池 | 7 |
| `02-512.rs` | 二、512 不是无限，默认值要按自己的机器算 | 2 |
| `03-512-3.txt` | 二、512 不是无限，默认值要按自己的机器算 | 4 |
| `04-keep-alive.rs` | 二、512 不是无限，默认值要按自己的机器算 | 1 |
| `05-512-5.rs` | 二、512 不是无限，默认值要按自己的机器算 | 5 |
| `06-spawn-blocking.txt` | 三、spawn_blocking 不能被取消，这是最容易踩的坑 | 4 |
| `07-spawn-blocking-7.txt` | 三、spawn_blocking 不能被取消，这是最容易踩的坑 | 4 |
| `08-spawn-blocking-8.txt` | 三、spawn_blocking 不能被取消，这是最容易踩的坑 | 2 |
| `09-spawn-blocking-9.txt` | 三、spawn_blocking 不能被取消，这是最容易踩的坑 | 2 |
| `10-sync-all.rs` | 四、sync_all 在异步路径上的真实顺序 | 6 |
| `11-durable-write.rs` | 四、sync_all 在异步路径上的真实顺序 | 9 |
| `12-write-durable.rs` | 第一层，Semaphore 限并发 | 16 |
| `13-semaphore.rs` | 第一层，Semaphore 限并发 | 5 |
| `14-new.rs` | 第二层，按字节预算控制 | 23 |
| `15-start-writer.rs` | 第三层，mpsc 写队列合并 | 13 |
| `16-snippet.txt` | 六、可观测与配置速查 | 4 |

共 16 个代码块，按原文出现顺序编号，一段一文件，保持原样（未格式化、未改变量名、未删注释）。
