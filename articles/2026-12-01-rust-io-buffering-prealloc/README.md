---
title: "Rust 文件 IO 缓冲与预分配，从 BufWriter 到 fallocate"
account: Rust 实战学习
author: Rust 实战学习
url: "https://mp.weixin.qq.com/s/kuqwazns4scOYw-ZyeLcJg"
link_status: published
draft_media_id: wS5nJk4dlcYQ2QZBv8V21vbmyXxjUbfVBPQZ9M4YamqKJKBVAw4TRaDEPYU2xkQb
push_title: "写 1 GiB 发了 1600 万次 write，Rust 缓冲该这么用"
published_at: 2026-12-01
collected_at: 2026-12-02
tags: [rust, io, 缓冲, 预分配, 性能优化]
languages: [rust, text]
snippet_count: 12
code_status: as-is
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# Rust 文件 IO 缓冲与预分配，从 BufWriter 到 fallocate

> 出处：微信公众号「Rust 实战学习」，`写 1 GiB 发了 1600 万次 write，Rust 缓冲该这么用`。
> 状态：文章截至收录时仍在草稿箱，**尚无 mp.weixin.qq.com 正式链接**。
> 草稿 media_id：`wS5nJk4dlcYQ2QZBv8V21vbmyXxjUbfVBPQZ9M4YamqKJKBVAw4TRaDEPYU2xkQb`。发布后请补齐 `url` 字段并把 `link_status` 改为 `published`。

## 代码块清单

| 文件 | 原文小节 | 行数 |
| --- | --- | --- |
| `01-file.rs` | 一、File 本身不带缓冲 | 4 |
| `02-default-buf-size.rs` | 一、File 本身不带缓冲 | 2 |
| `03-file-3.txt` | 一、File 本身不带缓冲 | 3 |
| `04-drop.rs` | 二、BufWriter 的 Drop 会把错误吞掉 | 8 |
| `05-write-records.rs` | 二、BufWriter 的 Drop 会把错误吞掉 | 21 |
| `06-write-all-read-exact.txt` | 三、write_all 与 read_exact 的边界 | 3 |
| `07-write-all.rs` | 三、write_all 与 read_exact 的边界 | 11 |
| `08-write-all-read-exact-8.txt` | 三、write_all 与 read_exact 的边界 | 5 |
| `09-set-len.rs` | 四、set_len 只改长度，不分配空间 | 3 |
| `10-set-len-10.txt` | 四、set_len 只改长度，不分配空间 | 3 |
| `11-preallocate.rs` | 四、set_len 只改长度，不分配空间 | 12 |
| `12-o-direct.txt` | 五、页缓存与 O_DIRECT 的取舍 | 3 |

共 12 个代码块，按原文出现顺序编号，一段一文件，保持原样（未格式化、未改变量名、未删注释）。
