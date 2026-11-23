---
title: 给 AI 装上 S3 工具箱，rustfs-mcp 高级实战指南
account: Rust 实战学习
author: Rust 实战学习
url: 待发布后回填
published_at: 待发布后回填
collected_at: 2026-11-24
tags: [rust, mcp, s3, 对象存储, AI, 配置模板, 速查表]
languages: [markdown, json]
material_type: reader-freebie
cta: 关注后回复「MCP」领取本文的工具参数速查表和客户端配置模板
link_status: draft
license_note: 原文未声明许可；物料整理自公开项目 rustfs/mcp 的 README 与源码
---

# rustfs-mcp · 读者领取物料

本目录是公众号文章《给 AI 装上 S3 工具箱，rustfs-mcp 高级实战指南》承诺给读者的领取物料。

> 关注后回复「MCP」领取本文的工具参数速查表和客户端配置模板。

## 物料清单

| 文件 | 说明 |
| --- | --- |
| [工具参数速查表.md](工具参数速查表.md) | 6 个配置项 + 10 个 MCP 工具的参数、默认值、关键约束速查 |
| [客户端配置模板/](client-config-templates/) | 4 份可直接复制改用的配置模板 |

## 客户端配置模板

| 模板 | 适用场景 |
| --- | --- |
| [01-命令行参数版.json](client-config-templates/01-命令行参数版.json) | 快速试用，参数一目了然 |
| [02-环境变量版.json](client-config-templates/02-环境变量版.json) | 推荐，密钥不落命令行 |
| [03-Docker版.json](client-config-templates/03-Docker版.json) | 本地不装 Rust 工具链 |
| [04-只读最小权限版.json](client-config-templates/04-只读最小权限版.json) | 日常只查不写，配合 IAM 只读策略 |

## 出处与核对依据

- 项目仓库：https://github.com/rustfs/mcp
- 官方文档：https://docs.rustfs.com/
- Release Notes：https://github.com/rustfs/mcp/releases
- 参数与行为依据：`src/server.rs`（工具实现）、`src/config.rs`（配置与优先级）、`src/s3_client.rs`（S3 封装）
- 整理时项目版本：v0.3.0（2026-11-24）

所有配置模板中的凭证均为占位符（如 `your_access_key`），不含真实密钥。使用前请按文章「给 AI 授权的安全边界」一节配置最小权限。
