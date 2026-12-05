---
title: "Rust 服务的内存天花板：三种背压方案与两个隐藏陷阱"
account: Rust 实战学习
author: Rust 实战学习
url: "https://mp.weixin.qq.com/s/H3Lob0-viBZ-fEjcZUvnzQ"
link_status: published
draft_media_id: Axz7oK7Ps88dKtS7yaXR4T44S5tvW4sjKt4cp53k5T6_NvrrERSTPNqfuFWSDFSB
push_title: "90% 的 Rust 内存问题，都栽在这两个隐藏陷阱上"
published_at: 2026-11-24
collected_at: 2026-12-02
tags: [rust, 性能优化, 内存管理, jemalloc]
languages: [bash, rust, text]
snippet_count: 9
code_status: as-is
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# Rust 服务的内存天花板：三种背压方案与两个隐藏陷阱

> 出处：微信公众号「Rust 实战学习」，`90% 的 Rust 内存问题，都栽在这两个隐藏陷阱上`。
> 状态：文章截至收录时仍在草稿箱，**尚无 mp.weixin.qq.com 正式链接**。
> 草稿 media_id：`Axz7oK7Ps88dKtS7yaXR4T44S5tvW4sjKt4cp53k5T6_NvrrERSTPNqfuFWSDFSB`。发布后请补齐 `url` 字段并把 `link_status` 改为 `published`。

## 代码块清单

| 文件 | 原文小节 | 行数 |
| --- | --- | --- |
| `01-main.rs` | 方案一：间接限界，把负载和并发都卡住 | 31 |
| `02-main-2.rs` | 方案一：间接限界，把负载和并发都卡住 | 48 |
| `03-byte-budget.rs` | 方案二：字节预算，约束字节而不是任务数 | 23 |
| `04-alloc.rs` | 方案三：全局限界，jemalloc 与那两个陷阱 | 25 |
| `05-new.rs` | 用 jemalloc 采集指标 | 56 |
| `06-sample-jemalloc.rs` | 用 jemalloc 采集指标 | 14 |
| `07-snippet.sh` | 两个让人怀疑人生的陷阱 | 1 |
| `08-max-memory.txt` | resident 才是那个对的指标 | 1 |
| `09-memory-limiter.rs` | 第四步：拿 resident 做背压 | 23 |

共 9 个代码块，按原文出现顺序编号，一段一文件，保持原样（未格式化、未改变量名、未删注释）。
