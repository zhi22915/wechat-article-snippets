---
title: "飞过月球的时间库，hifitime 把时间算到纳秒"
account: "Rust实战学习"
author: "Rust 实战学习"
url: ""  # 草稿待发布，暂无永久链接
published_at: 2026-11-22
collected_at: 2026-11-22
tags: [rust, 时间处理, 航天]
languages: [bash, rust, python]
snippet_count: 7
code_status: as-is
license_note: 原文未声明许可
link_status: draft
---

# 飞过月球的时间库，hifitime 把时间算到纳秒

- **公众号**：Rust实战学习
- **作者**：Rust 实战学习
- **发布日期**：2026-11-22（整理日期；文章当前在草稿箱，发布后请回填 url 与 published_at）
- **原文链接**：待发布
- **许可情况**：见 `license_note`；使用前请自行核对原文声明。

## 这段内容在讲什么

纳秒精度时间库 hifitime：跨 UTC/TAI/GPST 时间尺度、闰秒、Duration 与 TimeSeries 的可运行示例，含 Python 绑定。

## 代码块清单

| 文件 | 原文位置 | 语言 | 说明 | 状态 |
| --- | --- | --- | --- | --- |
| `snippets/01-cargo-add.sh` | 第 1 段代码 | bash | Rust 侧安装 hifitime | `as-is` |
| `snippets/02-pip-install.sh` | 第 2 段代码 | bash | Python 侧安装 hifitime | `as-is` |
| `snippets/03-epoch-basics.rs` | 第 3 段代码 | rust | 用 UTC/TAI 构造 Epoch，计算闰秒差并转 GPST | `as-is` |
| `snippets/04-duration.rs` | 第 4 段代码 | rust | Duration 的三种构造方式与取整 | `as-is` |
| `snippets/05-timeseries.rs` | 第 5 段代码 | rust | 用 TimeSeries 按固定步长遍历时间点 | `as-is` |
| `snippets/06-formatting.rs` | 第 6 段代码 | rust | ISO8601 / RFC2822 / RFC3339 格式化 | `as-is` |
| `snippets/07-python-bindings.py` | 第 7 段代码 | python | Python 交互式会话：构造 Epoch 并查看闰秒差 | `as-is` |

## 摘录与校对说明

- `as-is`：代码块直接摘自原文 Markdown 源文件，未改动缩进、引号与标识符。
- 第 7 篇 Python 示例为交互式 REPL 会话转录，保留 `>>>` 提示符，非可直接执行的脚本。

## 备注

- 代码对照 hifitime 官方 README 核对，NAIF SPICE 等验证结论见原文。
