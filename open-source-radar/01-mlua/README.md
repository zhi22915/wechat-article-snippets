---
title: "给 Rust 嵌入脚本语言，一个 crate 覆盖 Lua 全版本"
account: "Rust实战学习"
author: "Rust 实战学习"
url: ""  # 草稿待发布，暂无永久链接
published_at: 2026-11-22
collected_at: 2026-11-22
tags: [rust, lua, 嵌入式脚本]
languages: [toml, rust, bash]
snippet_count: 8
code_status: as-is
license_note: 原文未声明许可
link_status: draft
---

# 给 Rust 嵌入脚本语言，一个 crate 覆盖 Lua 全版本

- **公众号**：Rust实战学习
- **作者**：Rust 实战学习
- **发布日期**：2026-11-22（整理日期；文章当前在草稿箱，发布后请回填 url 与 published_at）
- **原文链接**：待发布
- **许可情况**：见 `license_note`；使用前请自行核对原文声明。

## 这段内容在讲什么

用 mlua 在 Rust 里嵌入 Lua：三种模式各一段可运行示例，覆盖同步嵌入、异步脚本和用 Rust 写 Lua 模块。

## 代码块清单

| 文件 | 原文位置 | 语言 | 说明 | 状态 |
| --- | --- | --- | --- | --- |
| `snippets/01-cargo-deps.toml` | 第 1 段代码 | toml | Cargo.toml 依赖：启用 lua54 与 vendored | `as-is` |
| `snippets/02-embed-lua-in-rust.rs` | 第 2 段代码 | rust | 在 Rust 里创建 Lua 运行时，传表给 Lua 并遍历 | `as-is` |
| `snippets/03-async-http-client.sh` | 第 3 段代码 | bash | 运行异步 HTTP 客户端示例 | `as-is` |
| `snippets/04-async-http-reqwest.sh` | 第 4 段代码 | bash | 带 serde 的 reqwest 异步示例 | `as-is` |
| `snippets/05-async-http-server.sh` | 第 5 段代码 | bash | 启动异步 HTTP 服务器并 curl 验证 | `as-is` |
| `snippets/06-cdylib-lib.toml` | 第 6 段代码 | toml | 把 crate 编译为 cdylib 以供 Lua 加载 | `as-is` |
| `snippets/07-lua-module.rs` | 第 7 段代码 | rust | 用 mlua 导出可被 Lua require 的 hello 函数 | `as-is` |
| `snippets/08-build-lua-module.sh` | 第 8 段代码 | bash | macOS 下编译并以软链接加载 Lua 模块 | `as-is` |

## 摘录与校对说明

- `as-is`：代码块直接摘自原文 Markdown 源文件，未改动缩进、引号与标识符。
- 第 7 篇 Python 示例为交互式 REPL 会话转录，保留 `>>>` 提示符，非可直接执行的脚本。

## 备注

- 所有 Rust 示例均对照 mlua 官方 README 核对，命令与 feature 组合保持原样。
