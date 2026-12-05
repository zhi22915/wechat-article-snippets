---
title: "Rust 里的 fsync 与 fdatasync，从标准库源码讲到落地实践"
account: Rust 实战学习
author: Rust 实战学习
url: "https://mp.weixin.qq.com/s/-Pph_tnxQjjIOuQvuFen0Q"
link_status: published
draft_media_id: wS5nJk4dlcYQ2QZBv8V21szH0BjR58-lUmCk85KAKAHntdFDeX6shLUbwBvXtrTO
push_title: "write_all 成功数据却丢了，Rust 持久化避坑指南"
published_at: 2026-11-29
collected_at: 2026-12-02
tags: [rust, fsync, 持久化, 标准库, 跨平台]
languages: [rust]
snippet_count: 11
code_status: as-is
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# Rust 里的 fsync 与 fdatasync，从标准库源码讲到落地实践

> 出处：微信公众号「Rust 实战学习」，`write_all 成功数据却丢了，Rust 持久化避坑指南`。
> 状态：文章截至收录时仍在草稿箱，**尚无 mp.weixin.qq.com 正式链接**。
> 草稿 media_id：`wS5nJk4dlcYQ2QZBv8V21szH0BjR58-lUmCk85KAKAHntdFDeX6shLUbwBvXtrTO`。发布后请补齐 `url` 字段并把 `link_status` 改为 `published`。

## 代码块清单

| 文件 | 原文小节 | 行数 |
| --- | --- | --- |
| `01-sync-all.rs` | 第二层，标准库源码里发生了什么 | 7 |
| `02-fsync.rs` | Linux 和其他 Unix | 19 |
| `03-os-datasync.rs` | 一个例外清单里的平台 | 9 |
| `04-os-fsync.rs` | macOS 的反转 | 9 |
| `05-fsync-5.rs` | Windows | 8 |
| `06-snippet.rs` | 第三层，目录为什么必须刷 | 5 |
| `07-atomic-write.rs` | 第四层，原子写四步法 | 26 |
| `08-bufwriter.rs` | 第五层，BufWriter 的坑 | 3 |
| `09-bufwriter-9.rs` | 第五层，BufWriter 的坑 | 1 |
| `10-sync-all-10.rs` | 第六层，异步 Rust 里的 sync | 7 |
| `11-asyncify.rs` | 第六层，异步 Rust 里的 sync | 10 |

共 11 个代码块，按原文出现顺序编号，一段一文件，保持原样（未格式化、未改变量名、未删注释）。
