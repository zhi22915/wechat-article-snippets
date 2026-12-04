# rustfs-mimalloc 的性能工具箱：从快速路径到内存归还的完整玩法

前两篇讲了 RustFS 怎么把 mimalloc V3 装进系统，以及迁移路上的那些坑。这篇换个视角，把 rustfs-mimalloc 提供的性能与观测能力系统过一遍。

这套 API 的设计思路很清楚：默认路径保持极简，进阶能力按需取用。你不用全部掌握，但要知道工具箱里有什么。等性能瓶颈出现时，能立刻找到趁手的那一件。

## 先看版本与能力探测

接入之后，第一件事是确认链接的到底是什么版本：

```rust
use rustfs_mimalloc::MiMalloc;

let version = MiMalloc::version(); // 30602 表示 V3.6.2 开发快照
```

版本号的计算规则是 `major * 10000 + minor * 100 + patch`。rustfs-mimalloc 0.7.4 锁定的是 30602，对应 V3.6.2 的 development snapshot。升级 crate 时，这个值会变，把它打进启动日志能帮你在故障排查时对齐环境。

接着确认分配器的能力：

```rust
let profiling = MiMalloc::profiling_enabled();
```

`profiling_enabled()` 返回链接的分配器是否支持分配采样。这个查询很实用，因为 `no_profile` feature 会通过 Cargo 的 feature unification 跨依赖生效。你以为自己没开，另一个依赖开了，采样就被全局关掉。运行时查一下，避免对着空 profile 文件发呆。

## 统计信息：把堆用量变成可读数据

mimalloc 最大的优势之一是统计丰富。rustfs-mimalloc 提供了四种查看方式：

```rust
let json = MiMalloc::stats_json();      // 结构化 JSON
let text = MiMalloc::stats_print();     // 人类可读文本
let info = MiMalloc::process_info();    // 进程内存信息结构体
let ptext = MiMalloc::process_info_print();
```

前两个给出分配器视角的统计，后两个给出进程视角的内存信息。做监控时，`stats_json()` 最适合喂给指标系统，解析成 gauge。排查问题时，`stats_print()` 直接打日志更方便。

统计是累积的，长时间运行会一直涨。需要按周期观测时，可以重置：

```rust
MiMalloc::stats_reset();
```

运行状态也能查：

```rust
let v = MiMalloc::option_get(mi_option_t::mi_option_purge_delay);
let size = MiMalloc::option_get_size(mi_option_t::mi_option_arena_purge_immediate_size);
let enabled = MiMalloc::option_is_enabled(mi_option_t::mi_option_show_stats);
let all = MiMalloc::options_print();
```

`option_get_clamp` 还能把值限制在指定区间，读取配置时自带边界保护。这组 API 让你可以把分配器配置做成可观测项，验证环境变量有没有生效。

## 内存归还：purge 的三种姿势

内存释放后留在分配器缓存里，是 RSS 居高不下的常见原因。rustfs-mimalloc 提供了三层归还机制。

第一层是启动时配置 `purge_delay`，RustFS 设为 0，释放即归还。

第二层是调整 arena 立即清理的阈值：

```text
mi_option_arena_purge_immediate_size
```

释放的大块超过这个阈值时立即归还，默认 32 MiB。这个选项的好处是精细，不用把所有 purge 都变成立即执行。对所有释放都立即归还，会在高频小分配场景里制造大量系统调用。

第三层是手动触发：

```rust
MiMalloc::arenas_purge();
```

文档说它会在主子进程里立即处理待清理的 arena 区间，可能触发操作系统内存调用并带来延迟，适合空闲服务主动释放内存。

还有线程级的：

```rust
MiMalloc::collect(force: bool);
```

它只回收调用线程当前的分配上下文，不保证进程级 RSS 下降。名字里的 `force` 容易让人误会，读完文档才知道作用域有限。监控大盘上 RSS 没掉，多半是因为只收集了局部。

## 小对象快速路径：快在哪

对象存储里 4 KB 小对象密集，分配器性能直接决定吞吐。mimalloc V3 为此暴露了一批快速路径，rustfs-mimalloc 把它们包装成了 Rust API。

分配侧：

```rust
unsafe {
    let ptr = MiMalloc::malloc_csize(size);      // 已知大小
    let zptr = MiMalloc::zalloc_csize(size);     // 已知大小且清零
    let wptr = MiMalloc::wmalloc_small(wsize);   // 以机器字为单位
    let wzptr = MiMalloc::wzalloc_small(wsize);
}
```

释放侧：

```rust
unsafe {
    MiMalloc::free_csize_nonnull(ptr, size);
    MiMalloc::free_small(ptr);
    MiMalloc::free_small_nonnull(ptr);
}
```

`csize` 系列要求调用时已知分配大小，走的是 constant-size 快速释放，能跳过页表查询。前面讲过，RustFS 的 `MiMallocAllocator` 包装层正是用了 `free_csize_nonnull`，把 `layout.size()` 传回去。

`wsize` 系列的单位是机器字，字节数要先用 `wsize_from_size` 转换：

```rust
let wsize = MiMalloc::wsize_from_size(64);
```

还有两个辅助查询：

```rust
let class = MiMalloc::good_size(1000);     // 该尺寸落到哪个 size class
let usable = MiMalloc::usable_size(ptr);   // 实际可用字节数
```

`good_size` 做容量规划时很有用，它告诉你请求会被向上取整到哪一档。分配器内部按 size class 管理，理解这个映射才能算准内存开销。它只是个查询，不分配也不改变现有分配。

这些 API 全都是 `unsafe`。契约包括：指针来自 mimalloc、size 和原始分配一致、`wsize` 不超过 `MI_SMALL_WSIZE_MAX`。拿不准就走普通的 `GlobalAlloc`，别为了几纳秒赌上内存安全。

## 原地扩展与保内容重分配

V3 新增了两个语义特殊的操作。

`expand` 可以尝试原地扩展一个块，不移动指针：

```rust
unsafe {
    let ptr = MiMalloc::expand(ptr, new_size);
}
```

它带着原始对齐和释放契约。启用 padding 的构建可能拒绝请求，所以结果要检查。

`rezalloc` 系列保证保留原内容，并对原本零初始化的块把新增部分也清零：

```rust
unsafe {
    let ptr = MiMalloc::rezalloc(ptr, new_size);
}
```

前置条件是原始块为零初始化。对应还有 `rezalloc_aligned`、`Heap::rezalloc`、`Heap::recalloc` 等变体。这类 API 适合追加写入的缓冲区，避免重新分配加拷贝，也避免手写 memset 漏掉新增区域。

## 专用堆与线程本地视图

默认的全局分配器之外，mimalloc 支持创建专用堆：

```rust
use rustfs_mimalloc::heap::Heap;

let heap = Heap::new().unwrap();
unsafe {
    let ptr = heap.malloc(128);
    rustfs_mimalloc_sys::mi_free(ptr as *mut core::ffi::c_void);
}
heap.delete();
```

专用堆适合生命周期独立的子系统，比如请求级的临时竞技场。用完后整个堆一起销毁，避免逐个释放。

更进一步，工作线程可以缓存堆视图，省掉每次分配时的 TLS 查找：

```rust
use rustfs_mimalloc::heap::Heap;

let heap = Heap::new().expect("heap allocation failed");
let local = heap.thread_local().expect("thread context unavailable");
unsafe {
    let ptr = local.zalloc_aligned(4096, 64);
    assert!(!ptr.is_null());
    rustfs_mimalloc_sys::mi_free(ptr.cast());
}
```

`ThreadHeap` 借用它所属的堆，既不 `Send` 也不 `Sync`。文档给了几条硬约束：留创建线程使用，在热循环外创建，别在线程局部析构函数里用，也别在显式线程终结后用。丢弃视图不会释放块，删除父堆会保留存活分配在主堆里。

对齐增长也有对应能力：

```rust
local.realloc_aligned(...);
local.rezalloc_aligned(...);
```

它们复用缓存的工作上下文，不做额外的 TLS 查询。要求原始块独占、对齐是 2 的幂、调用线程上下文已初始化。失败时保留原块。

还有个线程池提示：

```rust
rustfs_mimalloc::set_current_thread_in_threadpool();
```

自定义线程池的 worker 启动时调一下，给 mimalloc 打上线程池标记。Tokio 之类的运行时已经处理过，自己搭的线程池要手动补。

## profile 开关：默认开启，可编译掉

rustfs-mimalloc 默认带分配采样和自动 pprof 启动。不需要时可以编译掉：

```toml
[dependencies]
rustfs-mimalloc = { version = "0.7.4", features = ["no_profile"] }
```

这个 feature 会从分配和释放路径上移除采样，并禁用 `MIMALLOC_PROFILE` 自动启动。统计、错误回调、输出回调、安全与调试检查都保留。debug 构建里仍可能对受保护分配采样，方便排查。

两个关键提示。第一，Cargo feature 会跨依赖合并，任一依赖开了 `no_profile`，整条链接链上的分配采样都会被关掉。第二，性能收益要实测。crate 文档坦白说，本地测试里 64 KiB 分配变快，64 字节分配略慢，4 KiB 单线程没有可靠的提升结论。别凭直觉开关。

## 工具箱怎么用

把上面这些能力按用途归一下类：

| 需求 | 首选 API |
| --- | --- |
| 确认版本和能力 | `version()`、`profiling_enabled()` |
| 日常监控 | `stats_json()`、`process_info()` |
| 排查内存不降 | `arenas_purge()`、`collect()`、purge 相关 option |
| 小对象高频路径 | `malloc_csize` / `free_csize` 系列 |
| 追加写缓冲区 | `expand()`、`rezalloc()` 系列 |
| 请求级临时内存 | `Heap::new()`、`thread_local()` |
| 采样开销敏感 | `no_profile` feature |

这套工具箱的价值在于分层。日常只用一个 `#[global_allocator]`，遇到瓶颈再往下挖一层，用到快速路径再往下挖一层。每一层都有明确的适用边界和文档约束。

RustFS 的实践给出了一个可参考的节奏：生产路径保持最简，诊断能力用编译特性按需开启，内存归还策略在启动时一次配好，并且给运维留环境变量出口。把分配器当成一个需要设计的子系统，而不是一行声明，这是它值得借鉴的地方。

三篇写到这里，从源码集成到踩坑再到性能工具箱，rustfs-mimalloc 的全貌基本清晰了。真正上手时，建议先读一遍 crate 的 UPSTREAM_REVIEW 文档，那里记录了和上游 V3 快照对齐时的细节。

---

参考资料：

- rustfs-mimalloc 0.7.4 API 文档与 README（docs.rs / lib.rs）
- RustFS 源码 `rustfs/src/main.rs`、`rustfs/Cargo.toml`

关注 Rust 实战学习，持续拿下 Rust 工程里的硬骨头。
