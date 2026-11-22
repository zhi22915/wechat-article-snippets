---
title: "一个二进制两行配置，用 Rust 自建聊天服务器"
account: "Rust实战学习"
author: "Rust 实战学习"
url: ""  # 草稿待发布，暂无永久链接
published_at: 2026-11-22
collected_at: 2026-11-22
tags: [rust, xmpp, 自托管]
languages: [bash, toml]
snippet_count: 8
code_status: as-is
license_note: 原文未声明许可
link_status: draft
---

# 一个二进制两行配置，用 Rust 自建聊天服务器

- **公众号**：Rust实战学习
- **作者**：Rust 实战学习
- **发布日期**：2026-11-22（整理日期；文章当前在草稿箱，发布后请回填 url 与 published_at）
- **原文链接**：待发布
- **许可情况**：见 `license_note`；使用前请自行核对原文声明。

## 这段内容在讲什么

用 Rust 写的自托管 XMPP 服务器 Lonewolf：从两行配置启动到自有域名、Let's Encrypt 证书和账号管理的完整命令。

## 代码块清单

| 文件 | 原文位置 | 语言 | 说明 | 状态 |
| --- | --- | --- | --- | --- |
| `snippets/01-build.sh` | 第 1 段代码 | bash | 签出 v0.3.0 并以 --locked 构建服务器与管理工具 | `as-is` |
| `snippets/02-minimal-config.toml` | 第 2 段代码 | toml | 最小配置：只监听回环地址的 c2s 监听器 | `as-is` |
| `snippets/03-start-server.sh` | 第 3 段代码 | bash | 用指定配置文件启动 Lonewolf | `as-is` |
| `snippets/04-create-accounts.sh` | 第 4 段代码 | bash | 创建 alice/bob 两个 JID 并列出账号 | `as-is` |
| `snippets/05-custom-domain-tls.toml` | 第 5 段代码 | toml | 绑定自有域名并指定证书链与私钥 | `as-is` |
| `snippets/06-letsencrypt.toml` | 第 6 段代码 | toml | 为域名启用 Let's Encrypt 自动证书 | `as-is` |
| `snippets/07-letsencrypt-port.toml` | 第 7 段代码 | toml | 80 端口被占用时把 HTTP-01 验证改到 8080 | `as-is` |
| `snippets/08-account-management.sh` | 第 8 段代码 | bash | 账号的 list/get/password/delete 管理命令 | `as-is` |

## 摘录与校对说明

- `as-is`：代码块直接摘自原文 Markdown 源文件，未改动缩进、引号与标识符。
- 第 7 篇 Python 示例为交互式 REPL 会话转录，保留 `>>>` 提示符，非可直接执行的脚本。

## 备注

- 命令与 TOML 配置对照 Lonewolf v0.3.0 官方 README 核对，未改动路径与端口。
- 示例域名 `example.com`、JID `alice@localhost` / `bob@localhost` 均为文档占位值，无真实凭据。
