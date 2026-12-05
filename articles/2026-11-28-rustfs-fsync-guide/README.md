---
title: "RustFS 里的 fsync 与 fdatasync，一份被写进源码的持久化实战指南"
account: Rust 实战学习
author: Rust 实战学习
url: "https://mp.weixin.qq.com/s/ORqY8rPXvI8bAhGNMMq0qw"
link_status: published
draft_media_id: Axz7oK7Ps88dKtS7yaXR4ROefzB1DXVQ7yS9uXr1O6WfsMNm3v-8t8P92pDLiTqG
push_title: "RustFS 的 fsync 指南，五档取舍与组提交内幕"
published_at: 2026-11-28
collected_at: 2026-12-02
tags: [rust, rustfs, fsync, 持久化, 源码分析]
languages: [bash, rust]
snippet_count: 11
code_status: as-is
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# RustFS 里的 fsync 与 fdatasync，一份被写进源码的持久化实战指南

> 出处：微信公众号「Rust 实战学习」，`RustFS 的 fsync 指南，五档取舍与组提交内幕`。
> 状态：文章截至收录时仍在草稿箱，**尚无 mp.weixin.qq.com 正式链接**。
> 草稿 media_id：`Axz7oK7Ps88dKtS7yaXR4ROefzB1DXVQ7yS9uXr1O6WfsMNm3v-8t8P92pDLiTqG`。发布后请补齐 `url` 字段并把 `link_status` 改为 `published`。

## 代码块清单

| 文件 | 原文小节 | 行数 |
| --- | --- | --- |
| `01-sync-file.rs` | 先分清两个系统调用 | 9 |
| `02-fsync-dir-std.rs` | 先分清两个系统调用 | 11 |
| `03-fdatasync-rename-fsync.rs` | 提交点的铁律：fdatasync 到 rename 再到 fsync 目录 | 3 |
| `04-fdatasync-rename-fsync-4.rs` | 提交点的铁律：fdatasync 到 rename 再到 fsync 目录 | 2 |
| `05-snippet.sh` | 每桶覆盖怎么做到的 | 9 |
| `06-fsync-runtime.rs` | 性能优化一：给 fsync 单独开一个线程池 | 18 |
| `07-default-global-file-sync-limit.rs` | 性能优化一：给 fsync 单独开一个线程池 | 7 |
| `08-fsync.rs` | 性能优化二：组提交把多次 fsync 合并成一次 | 8 |
| `09-fsync-9.rs` | 性能优化二：组提交把多次 fsync 合并成一次 | 14 |
| `10-worker.rs` | 性能优化三：让热 worker 留在原地 | 5 |
| `11-snippet-11.sh` | 如何验证自己的部署 | 5 |

共 11 个代码块，按原文出现顺序编号，一段一文件，保持原样（未格式化、未改变量名、未删注释）。
