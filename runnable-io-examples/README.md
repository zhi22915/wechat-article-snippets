# Rust 文件 IO 四篇系列：可运行示例代码

这个工程把「Rust 实战学习」四篇系列文章里的代码片段，补全成能直接 `cargo run` 的完整示例。原文里的代码大多是片段、标准库源码摘录甚至伪代码，这份工程把它们收进一个 Cargo 项目，每篇的要点各成一个 example，**全部经过真实编译与运行验证**（Rust 1.100.0，macOS）。

## 快速开始

```bash
cd rust-io-examples
cargo run --example 01_buffered_write        # 跑单个示例
for ex in $(ls examples/*.rs | sed 's#examples/##;s#\.rs##'); do
  cargo run --quiet --example "$ex"          # 依次跑全部 10 个
done
```

依赖只有 `libc`（平台预分配）和 `tokio`（异步篇），`cargo build` 会自动拉取。

## 目录结构

```
rust-io-examples/
├── Cargo.toml
├── src/
│   └── lib.rs                       # 公共组件：文章里的核心函数补全为可复用库
└── examples/
    ├── 01_buffered_write.rs         # 第一篇：缓冲
    ├── 02_drop_swallows_error.rs    # 第一篇：Drop 吞错误
    ├── 03_write_all_read_exact.rs   # 第一篇：读写边界
    ├── 04_set_len_vs_fallocate.rs   # 第一篇：预分配
    ├── 05_tokio_durable_write.rs    # 第二篇：异步落盘
    ├── 06_semaphore_limiter.rs      # 第二篇：Semaphore 限并发
    ├── 07_byte_budget.rs            # 第二篇：字节预算
    ├── 08_write_queue.rs            # 第二篇：写队列攒批
    ├── 09_atomic_write.rs           # 第三篇：原子写 + 并发不变量
    ├── 10_fault_injection.rs        # 第三篇：故障注入
    ├── 11_semaphore_self_deadlock.rs # 番外：双层 acquire 自死锁复现
    ├── 12_barrier_deadlock.rs        # 番外：同步栅栏死锁复现
    ├── 13_barrier_concurrent_patterns.rs # 番外：Barrier 正确并发写法
    └── 14_sync_comparison.rs         # 番外：三形态并排对照
```

第四篇《fsync 系列收官清单》主要是表格、清单和排障树，没有独立算法代码，其要点已分散落在上面三个系列的示例与断言里。

## 示例与原文对照

| 示例 | 对应篇目·小节 | 原文代码形态 | 补全后验证的行为 |
| --- | --- | --- | --- |
| 01 | 缓冲与预分配·一、二 | `write_records` 片段 + 文字描述 | 1 万条记录，无缓冲 20000 次底层 write，BufWriter 降到 4 次 |
| 02 | 缓冲与预分配·二 | `BufWriter::Drop` 源码摘录 | 复现 Drop 吞错返回 Ok；flush / into_inner 捕获 StorageFull |
| 03 | 缓冲与预分配·三 | `write_all` 源码摘录 + `read_exact` 文档 | 单次 write 只写 1 字节、write_all 补齐；read_exact 提前 EOF 报 UnexpectedEof |
| 04 | 缓冲与预分配·四 | `posix_fallocate` 片段 | 64 MiB 稀疏文件占 0 块，预分配占 131072 块；缩小后不 seek 长出空洞 |
| 05 | 异步落盘与背压·四 | `durable_write` 片段 | tokio::fs 写后 sync_all，读回内容一致 |
| 06 | 异步落盘与背压·五（第一层） | `DiskLimiter` 结构体片段 | 40 任务 / 4 permit，实测峰值并发恰为 4；try_acquire 降级 |
| 07 | 异步落盘与背压·五（第二层） | `BudgetLimiter` 片段 | 峰值在途字节不超过预算，大请求占更多 permit |
| 08 | 异步落盘与背压·五（第三层） | `WriteReq` + `start_writer` 片段 | 20 个请求经 oneshot 全部确认，独立 worker 线程处理完退出 |
| 09 | 崩溃一致性·二、六 | `atomic_write` 完整模板 + 测试伪代码 | 8 万次并发读，中间态 0 次，四步提交不变量成立 |
| 10 | 崩溃一致性·六 | 故障注入文字描述 | 三个崩溃点重启后都是完整旧版或新版，残留 .tmp 被清理 |
| 11 | 番外·双层 acquire 死锁 | 文章片段 + 讲解 | 1/4 permit 死锁复现成功，40 任务正确写法峰值并发 4 |
| 12 | 番外·同步栅栏死锁 | 文章片段 + 讲解 | 数量不符/持牌等栅栏/代际错位三场景复现，正确写法 leader 数 1 |
| 13 | 番外·Barrier 并发写法 | 文章片段 + 讲解 | 单一变量 n / leader 收尾 1 次 / 3 代每代 leader 1 / 超时捕获死锁 |
| 14 | 番外·三形态合集 | 文章片段 + 讲解 | 双层 acquire 与 Barrier 死锁均超时复现，正确写法 leader 数 1，输出并排对照 |

## 补全时修正的原文问题

把片段变成可编译代码的过程中，发现并修正了原文里的几处问题：

1. **`io::Error::OTHER` 不存在**。原文《崩溃一致性模板》第五节 `cleanup_stale` 用了 `io::Error::OTHER`，Rust 1.100 里没有这个关联常量，改为 `io::Error::other("...")`。
2. **重复 acquire 会死锁**。这是补全 06 时实际踩到的：如果在任务里先 `acquire()`，再调用内部也 `acquire()` 的 `write_durable()`，同一把 Semaphore 的 permit 被自己占满，任务永久挂起。示例注释里写明了这个反面教材。
3. **`BufWriter` 的 flush 只调底层 write**。原文讲 `into_inner` 能接住错误，但要构造能触发它的底层 writer，必须让底层 `write` 返回错误，而不是 `flush`——`flush_buf` 不调底层 `flush`。02 用这个事实构造了准确的演示。
4. **`posix_fallocate` 是 Linux 专有**。原文提到 macOS 要靠 `F_PREALLOCATE`，`lib.rs` 用 `cfg` 分别落地了 Linux 的 `posix_fallocate` 与 macOS 的 `F_PREALLOCATE`，其他平台退化成写零填充。

## `src/lib.rs` 里的公共组件

| 组件 | 出处 | 说明 |
| --- | --- | --- |
| `write_records` | 第一篇·二 | BufWriter 三层收尾：flush → into_inner → sync_all |
| `preallocate` | 第一篇·四 | 跨平台真实预分配 |
| `tokio_durable_write` | 第二篇·四 | tokio 版写后 sync_all |
| `DiskLimiter` | 第二篇·五 | Semaphore 限并发，带 active/peak 埋点 |
| `BudgetLimiter` | 第二篇·五 | 每字节一个 permit 的字节预算 |
| `WriteReq` / `start_writer` | 第二篇·五 | mpsc 写队列 + 独立 worker 线程 |
| `retry_interrupted` | 第三篇·三 | 对 sync/rename 重试 Interrupted |
| `atomic_write` | 第三篇·二 | 四步原子写完整模板 |
| `sync_dir` / `cleanup_stale` | 第三篇·一、五 | 目录 fsync 与陈旧临时文件清理 |

## 实测输出摘要

```
01: 无缓冲 20000 次 write -> BufWriter 4 次，字节数一致
02: Drop 返回 Ok 吞掉错误；flush / into_inner 捕获 StorageFull
03: write 返回 Ok(1) 部分写；read_exact 报 UnexpectedEof
04: 64 MiB set_len 占 0 块，preallocate 占 131072 块
05: tokio 写后 sync_all，读回 34 字节一致
06: 40 任务 / 4 permit，峰值并发 4
07: 峰值在途字节 <= 预算 262144
08: 20 个写请求全部 oneshot 确认
09: 82427 次并发读，中间态 0 次
10: 三个崩溃点均落在完整旧版或新版，残留 .tmp 被清理
```

## 与文章的关系

这是文章的可执行配套，不改动原文。原文在 `rust-io-{buffering-prealloc,async-fsync-backpressure,crash-consistency-template}.md` 与 `rust-fsync-series-checklist.md`，四篇归档定稿在 `rust-io-best-practices-series-final.md`。
