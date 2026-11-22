# open-source-radar · 开源雷达系列

「Rust 实战学习」公众号「开源雷达」系列五篇文章的代码块归档。
按文章分为 5 个子目录，代码文件按原文出现顺序编号，保持原样摘录。

- 公众号：Rust实战学习
- 作者：Rust 实战学习
- 整理日期：2026-11-22
- 状态：文章已在草稿箱，尚未发布；发布后请回填各条目 README 的 `url` 与 `published_at`。

## 条目一览

| 日期 | 公众号 | 文章标题 | 语言 / 标签 | 代码数 | 状态 | 原文 |
| --- | --- | --- | --- | --- | --- | --- |
| 2026-11-22 | Rust实战学习 | 给 Rust 嵌入脚本语言，一个 crate 覆盖 Lua 全版本 | toml / rust / bash / rust、lua、嵌入式脚本 | 8 | `as-is` | 待发布 |
| 2026-11-22 | Rust实战学习 | 一个二进制两行配置，用 Rust 自建聊天服务器 | bash / toml / rust、xmpp、自托管 | 8 | `as-is` | 待发布 |
| 2026-11-22 | Rust实战学习 | 飞过月球的时间库，hifitime 把时间算到纳秒 | bash / rust / python / rust、时间处理、航天 | 7 | `as-is` | 待发布 |
| 2026-11-22 | Rust实战学习 | 内存从 1GB 降到 290MB，Discord 用 Rust 重写客户端 | — / rust、行业观察、gui | 0 | `as-is` | 待发布 |
| 2026-11-22 | Rust实战学习 | systemd 终于让 Rust 进来，但带着一串紧箍咒 | — / rust、行业观察、linux | 0 | `as-is` | 待发布 |

## 目录结构

```
open-source-radar/
├── README.md            # 本文件
├── 01-mlua/             # 8 个代码块（toml/rust/bash）
├── 02-lonewolf/         # 8 个代码块（bash/toml）
├── 03-hifitime/         # 7 个代码块（bash/rust/python）
├── 04-discord/          # 行业观察，无代码块
└── 05-systemd/          # 行业观察，无代码块
```

每个条目目录含 `README.md`（元数据 + 代码块清单）与 `snippets/`（按原文顺序编号的代码文件）。

## 快速检索

```bash
rg -n "mlua" 01-mlua/snippets/
rg -l "Epoch" 03-hifitime/snippets/*.rs
```
