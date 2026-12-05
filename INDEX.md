# 收录总表

本仓库收录微信公众号技术文章里的代码块，按出处归档。当前条目全部来自公众号「Rust 实战学习」的原创技术文章。16 个条目中，14 篇已正式发布并填入永久链接（`link_status: published`），标题列可直接点击跳转；余下 2 篇仍在草稿箱（`link_status: draft`），发布后补齐链接。

| 发布日期 | 条目 | 标题 | 语言 | 代码块 |
| --- | --- | --- | --- | --- |
| 2026-11-24 | [articles/2026-11-24-memory-backpressure](articles/2026-11-24-memory-backpressure/README.md) | [Rust 服务的内存天花板：三种背压方案与两个隐藏陷阱](https://mp.weixin.qq.com/s/H3Lob0-viBZ-fEjcZUvnzQ) | bash, rust, text | 9 |
| 2026-11-27 | [articles/2026-11-27-rustfs-mimalloc-integration](articles/2026-11-27-rustfs-mimalloc-integration/README.md) | [RustFS 如何把 mimalloc V3 装进对象存储：一份源码级集成拆解](https://mp.weixin.qq.com/s/Tia2FoSb8PYXLlsVOHwnxw) | rust, toml | 13 |
| 2026-11-27 | [articles/2026-11-27-rustfs-mimalloc-performance](articles/2026-11-27-rustfs-mimalloc-performance/README.md) | [rustfs-mimalloc 的性能工具箱：从快速路径到内存归还的完整玩法](https://mp.weixin.qq.com/s/J2jGSAGrmx2xuxbh3NVPGw) | rust, text, toml | 19 |
| 2026-11-27 | [articles/2026-11-27-rustfs-mimalloc-pitfalls](articles/2026-11-27-rustfs-mimalloc-pitfalls/README.md) | [mimalloc V3 迁移踩坑实录：从 option 设置到内存归还的五个暗雷](https://mp.weixin.qq.com/s/jDZxwlYFoRxw1jn1jYn39Q) | bash, rust, toml | 6 |
| 2026-11-28 | [articles/2026-11-28-rust-1-100-1-analysis](articles/2026-11-28-rust-1-100-1-analysis/README.md) | [Rust 1.100.1 发布：一个补丁背后的类型推断事故](https://mp.weixin.qq.com/s/xTeIj1aoNlXAyTKnSWaoyw) | bash, rust | 4 |
| 2026-11-28 | [articles/2026-11-28-rustfs-fsync-guide](articles/2026-11-28-rustfs-fsync-guide/README.md) | [RustFS 里的 fsync 与 fdatasync，一份被写进源码的持久化实战指南](https://mp.weixin.qq.com/s/ORqY8rPXvI8bAhGNMMq0qw) | bash, rust | 11 |
| 2026-11-29 | [articles/2026-11-29-minio-vs-rustfs-fsync](articles/2026-11-29-minio-vs-rustfs-fsync/README.md) | [MinIO 与 RustFS 的 fsync 对照，两种持久化哲学的分野](https://mp.weixin.qq.com/s/hiBOdBKTfsN5QgwTHxlDhg) | go, rust | 9 |
| 2026-11-29 | [articles/2026-11-29-rust-fsync-best-practices](articles/2026-11-29-rust-fsync-best-practices/README.md) | [Rust 里的 fsync 与 fdatasync，从标准库源码讲到落地实践](https://mp.weixin.qq.com/s/-Pph_tnxQjjIOuQvuFen0Q) | rust | 11 |
| 2026-12-01 | [articles/2026-12-01-rust-async-fsync-backpressure](articles/2026-12-01-rust-async-fsync-backpressure/README.md) | [Rust 异步落盘与背压，tokio 阻塞池的容量账](https://mp.weixin.qq.com/s/K5YaPA6csZ3Bm1n_YjXWPg) | rust, text | 16 |
| 2026-12-01 | [articles/2026-12-01-rust-crash-consistency-template](articles/2026-12-01-rust-crash-consistency-template/README.md) | [Rust 崩溃一致性工程模板，一份能抄进项目的原子写](https://mp.weixin.qq.com/s/5yZPZsoqlyM7wpFJ4tnTIQ) | rust, text | 8 |
| 2026-12-01 | [articles/2026-12-01-rust-fsync-checklist](articles/2026-12-01-rust-fsync-checklist/README.md) | [fsync 系列收官，一份能贴在工位上的 Rust 持久化清单](https://mp.weixin.qq.com/s/Ky29PCmo84RONP6xRX0mLQ) | bash, text | 7 |
| 2026-12-01 | [articles/2026-12-01-rust-io-buffering-prealloc](articles/2026-12-01-rust-io-buffering-prealloc/README.md) | [Rust 文件 IO 缓冲与预分配，从 BufWriter 到 fallocate](https://mp.weixin.qq.com/s/kuqwazns4scOYw-ZyeLcJg) | rust, text | 12 |

| 2026-12-03 | [articles/2026-12-03-semaphore-double-acquire](articles/2026-12-03-semaphore-double-acquire/README.md) | [40 个任务全卡住，我把 Semaphore 上了两道锁](https://mp.weixin.qq.com/s/k9zLAswaYpxUmCnBjggIRw) | rust | 5 |

| 2026-12-03 | [articles/2026-12-03-barrier-deadlock](articles/2026-12-03-barrier-deadlock/README.md) | [3 个任务等第 4 个人，Barrier 死锁拆解](https://mp.weixin.qq.com/s/ZRfwCKqCLWQNmZ0QRKEYtQ) | rust | 4 |

| 2026-12-04 | [articles/2026-12-04-barrier-concurrent-patterns](articles/2026-12-04-barrier-concurrent-patterns/README.md) | 栅栏用对了长什么样，四种并发写法拆解 | rust | 4 |

| 2026-12-04 | [articles/2026-12-04-sync-deadlock-comparison](articles/2026-12-04-sync-deadlock-comparison/README.md) | 两篇死锁一篇正确写法，三篇合一完整对照 | rust | 7 |

合计 16 个条目，145 个代码块。

## 可运行示例代码

[articles/](articles/) 里的代码是按原文形态收录的片段，部分带 `// ...` 省略或直接摘自标准库，不能直接编译。[runnable-io-examples/](runnable-io-examples/README.md) 把文件 IO 四篇系列的片段补全成一个完整的 Cargo 工程：公共组件放 `src/lib.rs`，14 个演示各成 example，`cargo run --example <名字>` 即可运行，全部经过 Rust 1.100 实机编译与运行验证。README 里附了示例与原文小节的对照表，以及补全时修正的原文问题（`io::Error::OTHER` 不存在、重复 acquire 死锁等）。其中 `11_semaphore_self_deadlock` 用超时保护完整复现了双层 acquire 的自死锁，`12_barrier_deadlock` 复现了同步栅栏的参与方不符、持牌等栅栏、代际错位三种死锁，`13_barrier_concurrent_patterns` 演示正确写法（单一变量驱动 n、leader 一次性收尾、多轮按代对齐、wait 套超时），`14_sync_comparison` 把三种形态跑在同一个进程里并输出并排对照，都不会让进程真的挂起。

## 配套工具脚本

文章生产流程的辅助脚本（Markdown 转微信 HTML、结构校验、批量推送等）放在 [tools/](tools/README.md)。本地绝对路径已脱敏为环境变量占位符，凭证不入库。
