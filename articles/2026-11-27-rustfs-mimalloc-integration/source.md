# RustFS 如何把 mimalloc V3 装进对象存储：一份源码级集成拆解

对象存储是典型的内存密集系统。一次 PUT 请求进来，要过鉴权、分片、纠删码、加密、校验、缓冲，几乎每一步都在分配内存。分配器选得好不好，直接决定 4 KB 小对象场景下的吞吐和延迟毛刺。

RustFS 把这件事做到了极致。它用 Rust 从零写的 S3 兼容对象存储，如今 32000+ star，全球装机超过 370 万。它的二进制里跑着一个叫 rustfs-mimalloc 的封装 crate，底层是微软 mimalloc 的 V3 版本，系统默认的 malloc 和常见的 jemalloc 都被换掉了。

这篇拆开 RustFS 的 `main.rs` 和 `Cargo.toml`，看它到底怎么把 mimalloc 装进去。代码全部来自真实源码，不是示意。

## 先认识 rustfs-mimalloc

很多人第一次看到这个名字，会以为它是 RustFS 内部用的私有 crate。实际上它独立发布在 crates.io，Apache-2.0 协议，当前版本 0.7.4，每月下载 3 万多。作者是 RustFS 团队成员，但设计上它服务于所有需要 mimalloc V3 的 Rust 项目。

它包装的是 mimalloc V3.6.2 开发快照，commit 固定在 `ea136f74`，对应的 C 版本号是 30602。注意这里有个细节：它锁定的是 development snapshot，不是正式 release tag。生产选型时要把这一点算进升级策略。

最小接入只需三行：

```rust
use rustfs_mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;
```

`MiMalloc` 实现了 `GlobalAlloc`，分配和重分配走 aligned API，释放走通用的 `mi_free` 路径，保证任意 Layout 的对齐都正确。这是它敢做系统分配器替换的底气。

## 第一层：四套 cfg 分支的全局分配器

打开 RustFS 的 `rustfs/src/main.rs`，最先看到的是一组条件编译。它没有简单地写死一个 `#[global_allocator]`，而是按特性组合分出四种情况。

第一种，开启 hotpath 性能分析且不在 Windows 上：

```rust
#[cfg(all(feature = "hotpath", feature = "hotpath-alloc", not(target_os = "windows")))]
#[global_allocator]
static GLOBAL: hotpath::CountingAllocator<MiMallocAllocator> =
    hotpath::CountingAllocator::with(MiMallocAllocator);
```

这里分配器被包了两层。内层是 RustFS 自己写的 `MiMallocAllocator`，外层是 hotpath 的 `CountingAllocator`，用来按调用点统计分配量。做性能剖析时，你能看到究竟是哪个函数吃掉了内存。

第二种，同样是 hotpath 但在 Windows 上：

```rust
#[cfg(all(feature = "hotpath", feature = "hotpath-alloc", target_os = "windows"))]
#[global_allocator]
static GLOBAL: hotpath::CountingAllocator<std::alloc::System> =
    hotpath::CountingAllocator::with(std::alloc::System);
```

Windows 上回退到系统分配器。原因在 crate 文档里写得很清楚，mimalloc 的 `override` feature 在非 Windows 平台才生效，Windows 上的替换路径另有讲究。

第三种，常规 Linux 和 macOS 构建：

```rust
#[cfg(all(
    not(feature = "diagnostic-allocator-live"),
    not(all(feature = "hotpath", feature = "hotpath-alloc")),
    not(target_os = "windows")
))]
#[global_allocator]
static GLOBAL: rustfs_mimalloc::MiMalloc = rustfs_mimalloc::MiMalloc;
```

这是生产二进制的默认路径，直接用裸的 `MiMalloc`，没有统计包装层，性能损耗最低。

第四种，开了 `diagnostic-allocator-live` 诊断特性：

```rust
#[cfg(all(
    feature = "diagnostic-allocator-live",
    not(target_os = "windows"),
    not(all(feature = "hotpath", feature = "hotpath-alloc"))
))]
#[global_allocator]
static GLOBAL: MiMallocAllocator = MiMallocAllocator;
```

走一层轻量包装，只记录分配量的增减，不做 hotpath 那种细粒度归因。

四种组合的背后是一个清晰的原则：默认路径零开销，诊断能力按需加载，Windows 单独处理。把分配器替换做成编译期决策，而不是运行时开关，符合 Rust 的零成本抽象思路。

## 第二层：MiMallocAllocator 包装层做了什么

前两种和第四种分支都用到了 `MiMallocAllocator`。这是 RustFS 自己实现的一个 `GlobalAlloc`，核心是把四个方法转发给 mimalloc，同时插入诊断记录。

以分配为例：

```rust
unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
    let ptr = unsafe { rustfs_mimalloc::MiMalloc.alloc(layout) };
    if !ptr.is_null() {
        rustfs::memory_observability::record_diagnostic_global_allocator_resize(0, layout.size());
    }
    ptr
}
```

调用 mimalloc 拿到指针，成功后记账。这里有个值得注意的条件，`if !ptr.is_null()`，只有分配成功才记录增长。分配失败时 `GlobalAlloc::alloc` 返回空指针是合法行为，记账必须跟着实际结果走。

释放路径更有意思：

```rust
unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
    let ptr = unsafe { NonNull::new_unchecked(ptr) };
    unsafe { rustfs_mimalloc::MiMalloc::free_csize_nonnull(ptr, layout.size()) };
    rustfs::memory_observability::record_diagnostic_global_allocator_resize(layout.size(), 0);
}
```

它没有调用通用的 `mi_free`，而是调用了 `free_csize_nonnull`，把分配时的 size 也传了回去。这是 mimalloc V3 新暴露的 constant-size 快速释放路径。分配器已知大小时，走这条路径可以跳过页表查询，直接定位对应的 size class。

重分配同理：

```rust
unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
    let new_ptr = unsafe { rustfs_mimalloc::MiMalloc.realloc(ptr, layout, new_size) };
    if !new_ptr.is_null() {
        rustfs::memory_observability::record_diagnostic_global_allocator_resize(
            layout.size(),
            new_size,
        );
    }
    new_ptr
}
```

记账用的差值是从 `layout.size()` 到 `new_size`，反映真实的内存增减。整个包装层的所有 unsafe 块都附有 SAFETY 注释，说明指针来源和 Layout 契约由 `GlobalAlloc` 保证。这是系统级 Rust 代码应有的严谨度。

一个容易忽略的点：`free_csize_nonnull` 要求 size 必须和原始分配契约一致。这意味着包装层不能自己改 Layout，转发时必须原样传递。代码确实这么做了。

## 第三层：Cargo.toml 里的平台差异化

分配器选型在依赖声明阶段就已经分叉。看 `rustfs/Cargo.toml`：

```toml
# 通用依赖
rustfs-mimalloc = { workspace = true }

[target.'cfg(target_os = "linux")'.dependencies]
libsystemd.workspace = true
rustfs-mimalloc = { workspace = true, features = ["no_thp"] }
rustfs-mimalloc-sys = "0.7.4"
```

Linux 上额外开了 `no_thp` feature。这个开关关闭 Transparent Huge Pages，正是解决 RSS 虚高和内存膨胀的关键。上一篇讲内存背压时提过 THP 的坑，RustFS 在这里从编译期就把它掐掉了。

`rustfs-mimalloc-sys` 被显式声明为直接依赖，因为 `main.rs` 里要用到 `mi_option_t` 枚举。这类底层类型通过 sys crate 暴露，属于有意为之的紧耦合。

工作区根目录统一锁版本：

```toml
rustfs-mimalloc = { version = "0.7.4" }
```

feature 定义里还有一个关键点：

```toml
diagnostic-allocator-live = []
```

它是空数组，纯粹作为编译开关存在，不拉任何额外依赖。

热路径特性则是一条长长的列表：

```toml
hotpath-alloc = [
    "hotpath",
    "hotpath/hotpath-alloc",
    "rustfs-audit/hotpath-alloc",
    "rustfs-common/hotpath-alloc",
    ...
]
```

它把几十个内部 crate 的 hotpath-alloc 特性一起打开，实现跨模块的统一分配归因。这套设计让性能剖析能覆盖从 S3 协议层到纠删码层的完整调用链。

## 第四层：main 函数里的启动时序

最后看 `main()` 的前几行：

```rust
fn main() -> std::process::ExitCode {
    #[cfg(target_os = "linux")]
    #[allow(unsafe_code)]
    // SAFETY: The binary entrypoint runs this before RustFS creates any threads.
    unsafe {
        rustfs_mimalloc::MiMalloc::option_set_default(
            rustfs_mimalloc_sys::mi_option_t::mi_option_purge_delay,
            0,
        );
    }
    let _hotpath_guard = hotpath::HotpathGuardBuilder::new("main").build();
    rustfs::startup_entrypoint::run_process()
}
```

`mi_option_purge_delay` 设为 0，意思是 mimalloc 释放内存后立即归还操作系统，不留在自己的缓存里等待延迟清理。对对象存储这种负载波动大的服务，这能避免高峰过后 RSS 长期居高不下。

时序至关重要。注释明确写了「在 RustFS 创建任何线程之前」。原因在 crate 文档里：

> Upstream option storage is not atomic. Configure options before starting other threads, or otherwise exclude every concurrent mimalloc access.

V3 上游的选项存储不是原子的，并发修改没有保证。所以所有 option setter 在 V3 封装里都标成了 `unsafe`，调用方必须自己保证时序安全。RustFS 把它放在 `main()` 最开头，是标准答案。

这里还有个细节值得停一下：RustFS 用的是 `option_set_default`，而 crate README 的示例用的是 `option_set`。两者语义不同，下一篇专门拆这个坑。

## 四个设计决策的取舍

把整条链路串起来，RustFS 的分配器方案可以总结成四个决策。

| 决策点 | RustFS 的选择 | 换来什么 |
| --- | --- | --- |
| 底层分配器 | mimalloc V3.6.2 快照 | 小对象分配与释放的快速路径 |
| 默认包装层 | 无，直接裸用 | 生产路径零额外开销 |
| Linux 专属 feature | no_thp | 规避大页导致的 RSS 膨胀 |
| purge_delay | 默认 0，可被环境变量覆盖 | 释放即归还，兼顾运维可调 |

这套方案不是照抄文档能得来的。它把编译器特性、平台差异、可观测性和启动时序编成了一个整体。对做系统级 Rust 的团队来说，`main.rs` 这一百多行本身就是一份可参考的模板。

下一篇我们钻进坑里，看 option 设置的时序陷阱和 V3 迁移的那些暗雷。

---

参考资料：

- RustFS 源码 `rustfs/src/main.rs`、`rustfs/Cargo.toml`、`Cargo.toml`（GitHub 仓库 rustfs/rustfs）
- rustfs-mimalloc 0.7.4 crate 文档与 README（docs.rs / lib.rs）

关注 Rust 实战学习，持续拿下 Rust 工程里的硬骨头。
