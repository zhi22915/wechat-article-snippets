---
title: "mimalloc V3 迁移踩坑实录：从 option 设置到内存归还的五个暗雷"
account: Rust 实战学习
author: Rust 实战学习
url: "https://mp.weixin.qq.com/s/jDZxwlYFoRxw1jn1jYn39Q"
link_status: published
draft_media_id: Axz7oK7Ps88dKtS7yaXR4ZLemFiIXePvJxOvjBk_-cuXJ_eSuQzYBJVJGNiDBUoB
push_title: "mimalloc V3 迁移避坑指南，五个暗雷逐个拆"
published_at: 2026-11-27
collected_at: 2026-12-02
tags: [rust, rustfs, mimalloc, 踩坑, 配置]
languages: [bash, rust, toml]
snippet_count: 6
code_status: as-is
license_note: 原文未声明许可；代码为公众号原创，收录仅作技术参考
---

# mimalloc V3 迁移踩坑实录：从 option 设置到内存归还的五个暗雷

> 出处：微信公众号「Rust 实战学习」，`mimalloc V3 迁移避坑指南，五个暗雷逐个拆`。
> 状态：文章截至收录时仍在草稿箱，**尚无 mp.weixin.qq.com 正式链接**。
> 草稿 media_id：`Axz7oK7Ps88dKtS7yaXR4ZLemFiIXePvJxOvjBk_-cuXJ_eSuQzYBJVJGNiDBUoB`。发布后请补齐 `url` 字段并把 `link_status` 改为 `published`。

## 代码块清单

| 文件 | 原文小节 | 行数 |
| --- | --- | --- |
| `01-option-set-option-set-default.rs` | 坑一：option_set 和 option_set_default 不是一回事 | 2 |
| `02-option-set-option-set-default-2.rs` | 坑一：option_set 和 option_set_default 不是一回事 | 4 |
| `03-safety.rs` | 坑二：所有 option setter 都是 unsafe，时序由你负责 | 7 |
| `04-thp.toml` | 坑三：THP 大页让内存统计彻底失真 | 2 |
| `05-thp-5.sh` | 坑三：THP 大页让内存统计彻底失真 | 1 |
| `06-global.rs` | 坑四：override feature 的平台差异 | 4 |

共 6 个代码块，按原文出现顺序编号，一段一文件，保持原样（未格式化、未改变量名、未删注释）。
