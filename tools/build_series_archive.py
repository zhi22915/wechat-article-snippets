#!/usr/bin/env python3
# 来源：公众号「Rust 实战学习」文章配套工作流脚本
# 用途：把多篇文章源稿拼成一份归档定稿 Markdown，正文逐字一致
# 说明：本地绝对路径已脱敏为环境变量占位符，使用前按本机情况设置。

# 生成「Rust 文件 IO 最佳实践四篇系列」归档定稿 Markdown
# 四篇正文逐字收录自源稿，不改动正文内容
import os

WD = "${WORKDIR}"

SOURCES = [
    ("rust-io-buffering-prealloc.md", "写 1 GiB 发了 1600 万次 write，Rust 缓冲该这么用",
     "wS5nJk4dlcYQ2QZBv8V21vbmyXxjUbfVBPQZ9M4YamqKJKBVAw4TRaDEPYU2xkQb",
     "从标准库源码拆起：File 不带缓冲、BufWriter 的 Drop 吞错误、set_len 只改长度不分配块，再落到预分配、页缓存与 O_DIRECT 的取舍。"),
    ("rust-async-fsync-backpressure.md", "P99 从 20 毫秒涨到 4 秒，tokio 阻塞池的容量账",
     "wS5nJk4dlcYQ2QZBv8V21g6TLBEHkQ80RvrsDlPKibMt8VS1Knj9tXXje1dhdx4-",
     "tokio::fs 的每次操作都在阻塞池，默认 512 线程也有打满的时候。讲清 complete_inflight 的顺序保证，给出 Semaphore、字节预算、写队列三层背压。"),
    ("rust-crash-consistency-template.md", "断电后配置变 0 字节，一份能抄的原子写模板",
     "wS5nJk4dlcYQ2QZBv8V21rQ1YwXAd9qEj0-DAmGSnfqDF6qX1ezQqBBZiX4JXKrU",
     "一份能直接抄进项目的原子写模板：写数据、sync_data、rename、sync_all 目录四步提交，配 ErrorKind 分类、残留清理与故障注入测试。"),
    ("rust-fsync-series-checklist.md", "fsync 系列收官，一份能贴工位的 Rust 持久化清单",
     "wS5nJk4dlcYQ2QZBv8V21ptmU9ZgoTnqIlCnfNtU0kiftkqOzJVAtX4O5WCDDVLW",
     "把七篇源码剖析压成三层模型、三平台语义速查、五档 durability 对照、四套场景清单与一棵排障决策树。"),
]

HEAD = """# Rust 文件 IO 最佳实践四篇系列（归档定稿）

这是一份归档定稿，把 2026-12-01 推送到「Rust 实战学习」公众号草稿箱的四篇系列文章收进同一个 Markdown 文件。四篇正文逐字收录自各自源稿，未作改动。需要单独文件的话，工作区保留了每篇独立的 `.md` 源稿与 `.html` 微信版。

---

## 一、发布信息

| 项 | 内容 |
| --- | --- |
| 公众号 | Rust 实战学习 |
| 推送日期 | 2026-12-01 |
| 系列方向 | 文件 IO 缓冲与预分配 / 异步落盘与背压 / 崩溃一致性模板 / fsync 系列收官清单 |
| 封面 | 默认湖景图（配置 `WECHAT_MP_COVER`），裁剪为 900×383，`cover-default-2351.jpg` |
| 封面 thumb_media_id | `wS5nJk4dlcYQ2QZBv8V21lTDuqrXvZ2dNKrZNT-xVM2dYlMMywAKIKooQ7HB7YTW` |
| 文风自检 | 四篇均通过：破折号 0 / 违禁词 0 / 否定框架 0 |

四篇标题与草稿 media_id：

| # | 推送标题 | 草稿 media_id |
| --- | --- | --- |
| 1 | 写 1 GiB 发了 1600 万次 write，Rust 缓冲该这么用 | `wS5nJk4dlcYQ2QZBv8V21vbmyXxjUbfVBPQZ9M4YamqKJKBVAw4TRaDEPYU2xkQb` |
| 2 | P99 从 20 毫秒涨到 4 秒，tokio 阻塞池的容量账 | `wS5nJk4dlcYQ2QZBv8V21g6TLBEHkQ80RvrsDlPKibMt8VS1Knj9tXXje1dhdx4-` |
| 3 | 断电后配置变 0 字节，一份能抄的原子写模板 | `wS5nJk4dlcYQ2QZBv8V21rQ1YwXAd9qEj0-DAmGSnfqDF6qX1ezQqBBZiX4JXKrU` |
| 4 | fsync 系列收官，一份能贴工位的 Rust 持久化清单 | `wS5nJk4dlcYQ2QZBv8V21ptmU9ZgoTnqIlCnfNtU0kiftkqOzJVAtX4O5WCDDVLW` |

四篇摘要：

1. 从标准库源码拆起：File 不带缓冲、BufWriter 的 Drop 吞错误、set_len 只改长度不分配块，再落到预分配、页缓存与 O_DIRECT 的取舍。
2. tokio::fs 的每次操作都在阻塞池，默认 512 线程也有打满的时候。讲清 complete_inflight 的顺序保证，给出 Semaphore、字节预算、写队列三层背压。
3. 一份能直接抄进项目的原子写模板：写数据、sync_data、rename、sync_all 目录四步提交，配 ErrorKind 分类、残留清理与故障注入测试。
4. 把七篇源码剖析压成三层模型、三平台语义速查、五档 durability 对照、四套场景清单与一棵排障决策树。

---

## 二、正文

以下四篇正文逐字收录自源稿，篇与篇之间用分隔线隔开。

"""

APPENDIX = """

---

## 附录 A：一手资料来源

四篇内容全部基于权威源码与官方文档核对，无二手推测。来源如下，均取自 `rust-lang/rust` 1.90.0 与 tokio master：

| 来源 | 关键事实 |
| --- | --- |
| `library/std/src/sys/io/mod.rs` | `DEFAULT_BUF_SIZE = 8 * 1024`（espidf 为 512） |
| `library/std/src/io/buffered/bufwriter.rs` | `Drop` 里 `let _r = self.flush_buf();` 静默吞错；`into_inner` 返回 `Result` 可捕获 |
| `library/std/src/io/mod.rs` | `write_all` 循环并对 `Interrupted` 重试，`Ok(0)` 转 `WriteZero`；`read_exact` 遇 EOF 转 `UnexpectedEof` 且缓冲内容 unspecified |
| `library/std/src/fs.rs` | `set_len` 底层 `inner.truncate`（ftruncate，稀疏空洞不分配块），光标不变；1.90 无稳定 allocate/fallocate API；`File` 的 Drop 忽略 close 错误 |
| `library/std/src/io/error.rs` | ErrorKind 变体清单，含 StorageFull / QuotaExceeded / CrossesDevices / FileTooLarge 等 |
| tokio `runtime/builder.rs` | `max_blocking_threads` 默认 512 |
| tokio `runtime/blocking/pool.rs` | `KEEP_ALIVE = 10s` |
| tokio `spawn_blocking` 文档 | 任务无法 abort，runtime shutdown 会无限等待已启动任务，`shutdown_timeout` 不取消任务；常驻任务应 `thread::spawn` |
| tokio `tokio/src/fs/file.rs` | `sync_all` 先 `complete_inflight().await` 再 `asyncify`（spawn_blocking） |
| tokio `tokio/src/sync/semaphore.rs` | `acquire` / `try_acquire` / `acquire_owned` / `acquire_many_owned` / `add_permits` / `MAX_PERMITS` |

## 附录 B：工作区文件清单

| 文件 | 用途 |
| --- | --- |
| `rust-io-buffering-prealloc.md` / `.html` | 第一篇源稿 / 微信内联样式版 |
| `rust-async-fsync-backpressure.md` / `.html` | 第二篇源稿 / 微信版 |
| `rust-crash-consistency-template.md` / `.html` | 第三篇源稿 / 微信版 |
| `rust-fsync-series-checklist.md` / `.html` | 第四篇源稿 / 微信版 |
| `cover-default-2351.jpg` | 默认封面，900×383，四篇共用 |
| `push_best_practices_series.sh` | 批量推送脚本：一次上传封面，四篇复用 thumb_media_id |
| `md2wechat.py` | Markdown 转微信内联样式 HTML 的转换脚本 |
| 本文件 | 四篇系列归档定稿 |

## 附录 C：按需可选项

- 四篇草稿均未发布，建议在公众号后台逐篇核对排版与封面显示后再发布。
- 默认封面配置路径有两处笔误（`/User` 少 s、`Download` 少 s），实际文件在 `${DEFAULT_COVER_PATH}`，建议顺手修正配置，避免其他脚本读它时找不到文件。
"""

parts = [HEAD]
bodies = []
for fname, title, media_id, digest in SOURCES:
    with open(os.path.join(WD, fname), encoding="utf-8") as f:
        body = f.read().strip()
    bodies.append(body)
    parts.append(body)
    parts.append("\n\n---\n")
parts.append(APPENDIX)

out = "".join(parts)
out_path = os.path.join(WD, "rust-io-best-practices-series-final.md")
with open(out_path, "w", encoding="utf-8") as f:
    f.write(out)

print("生成:", out_path)
print("总字符数:", len(out))
print("收录正文篇数:", len(bodies))
for i, b in enumerate(bodies, 1):
    print(f"  第 {i} 篇 {len(b)} 字符")
