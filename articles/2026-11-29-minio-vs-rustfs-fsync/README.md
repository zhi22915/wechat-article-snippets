---
title: "MinIO 与 RustFS 的 fsync 对照，两种持久化哲学的分野"
account: Rust 实战学习
author: Rust 实战学习
url: "https://mp.weixin.qq.com/s/hiBOdBKTfsN5QgwTHxlDhg"
link_status: published
draft_media_id: wS5nJk4dlcYQ2QZBv8V21sE0oNburvYq-0Crwg2lF5LJs7GblZXiAPrXGk7KEcc5
push_title: "MinIO 默认不刷目录，RustFS 凭什么说更安全"
published_at: 2026-11-29
collected_at: 2026-12-02
tags: [rust, minio, rustfs, fsync, 对象存储, 对照]
languages: [go, rust]
snippet_count: 9
code_status: as-is
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# MinIO 与 RustFS 的 fsync 对照，两种持久化哲学的分野

> 出处：微信公众号「Rust 实战学习」，`MinIO 默认不刷目录，RustFS 凭什么说更安全`。
> 状态：文章截至收录时仍在草稿箱，**尚无 mp.weixin.qq.com 正式链接**。
> 草稿 media_id：`wS5nJk4dlcYQ2QZBv8V21sE0oNburvYq-0Crwg2lF5LJs7GblZXiAPrXGk7KEcc5`。发布后请补齐 `url` 字段并把 `link_status` 改为 `published`。

## 代码块清单

| 文件 | 原文小节 | 行数 |
| --- | --- | --- |
| `01-snippet.go` | 一、先看两个项目的"刷盘入口" | 6 |
| `02-sync-file.rs` | 一、先看两个项目的"刷盘入口" | 9 |
| `03-vs.go` | 二、刷盘时机，摊进每次写 vs 集中在提交点 | 3 |
| `04-vs-4.go` | 二、刷盘时机，摊进每次写 vs 集中在提交点 | 8 |
| `05-fsync.rs` | 三、目录 fsync，最大的分水岭 | 3 |
| `06-fsync-6.go` | 三、目录 fsync，最大的分水岭 | 6 |
| `07-fsync-7.go` | 三、目录 fsync，最大的分水岭 | 2 |
| `08-fsync-8.go` | 三、目录 fsync，最大的分水岭 | 6 |
| `09-fsync-runtime.rs` | 五、性能工程，专用线程池与组提交 | 10 |

共 9 个代码块，按原文出现顺序编号，一段一文件，保持原样（未格式化、未改变量名、未删注释）。
