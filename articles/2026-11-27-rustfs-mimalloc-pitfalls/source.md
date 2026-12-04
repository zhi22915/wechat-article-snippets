# mimalloc V3 迁移踩坑实录：从 option 设置到内存归还的五个暗雷

把 mimalloc 接进项目，最危险的是写出一段能编译、能运行、压测也看不出问题的代码，然后在生产高峰的某个瞬间突然炸掉。写错 API 反倒容易发现。

rustfs-mimalloc 封装的是 mimalloc V3.6.2 开发快照。从 0.5 迁移到 V3，上游改了不少语义，crate 文档里专门列了一长串迁移说明。这些说明读起来像安全条款，每一条背后都有人踩过坑。

这篇挑五个最容易中招的点，结合 RustFS 的真实用法拆解。

## 坑一：option_set 和 option_set_default 不是一回事

crate README 的 Quick Start 里，配置 purging 用的是这个写法：

```rust
// Configure before starting other threads.
unsafe { MiMalloc::option_set(mi_option_t::mi_option_purge_delay, 0); }
```

而 RustFS 源码 `main.rs` 里用的是另一个：

```rust
rustfs_mimalloc::MiMalloc::option_set_default(
    rustfs_mimalloc_sys::mi_option_t::mi_option_purge_delay,
    0,
);
```

两个名字只差一个后缀，语义差很远。

`option_set` 是强制设置，直接覆盖环境变量和任何显式配置。`option_set_default` 只写一个兜底值，如果环境变量或显式设置已经给了值，它就不生效。docs.rs 对后者的描述是：

> Set a fallback value without overriding an environment or explicit setting.

RustFS 选 `option_set_default` 是有意的。它给了一个合理的默认值，同时把最终控制权留给运维。部署时只要设置 `MIMALLOC_PURGE_DELAY` 环境变量，就能覆盖代码里的 0，无需重新编译。

这是个很值得学的模式。分配器参数往往和具体负载强相关，写死在代码里会让运维失去调节手段。用 default 版本设置基线，用环境变量留出逃生口，两边都照顾到。

反过来，如果你确认某个参数必须锁死，比如涉及正确性，就该用 `option_set`。选错 API 的后果很隐蔽：你以为改了配置，实际被环境变量盖掉，压测数据全对不上。

## 坑二：所有 option setter 都是 unsafe，时序由你负责

V3 封装里，`option_set`、`option_enable`、`option_disable`、`option_set_enabled`、`option_set_enabled_default` 全都标成了 `unsafe`。文档给出的理由很直接：

> Upstream option storage is not atomic. Configure options before starting other threads, or otherwise exclude every concurrent mimalloc access.

上游的选项存储没有原子性保证。多个线程同时改，或者一边改一边分配，行为未定义。

RustFS 的做法是把调用放在 `main()` 第一行，并附上注释：

```rust
// SAFETY: The binary entrypoint runs this before RustFS creates any threads.
unsafe {
    rustfs_mimalloc::MiMalloc::option_set_default(
        rustfs_mimalloc_sys::mi_option_t::mi_option_purge_delay,
        0,
    );
}
```

这个 `unsafe` 标记的是时序契约。编译器查不了「有没有别的线程在跑」，只能靠人判断。

在库代码里做这件事要格外小心。如果某个 library 的 `init()` 函数里设置 option，而调用方可能在多线程环境里调用它，就会埋雷。安全的做法是把配置收敛到进程入口，或者用环境变量在进程启动前完成配置。

`mi_option_unsafe_guarded_precise` 这个名字本身就是警告。文档特别提醒，不要给需要对齐的 Rust 分配启用它。名字里的 unsafe 不是摆设。

## 坑三：THP 大页让内存统计彻底失真

`no_thp` 这个 feature 在 RustFS 的 Linux 依赖里被显式打开：

```toml
[target.'cfg(target_os = "linux")'.dependencies]
rustfs-mimalloc = { workspace = true, features = ["no_thp"] }
```

它关掉的是 Transparent Huge Pages。这个 Linux 特性会在后台把小的物理页合并成大页，对某些工作负载有好处，对分配器统计却是灾难。

上一篇讲内存背压时详述过原因。THP 会把 4 KiB 的分配搬到 2 MiB 的大页上，导致 RSS 暴涨，而且这部分内存不会被记为 resident。你用 jemalloc 或 mimalloc 的统计看用量，和操作系统报的 RSS 对不上，根源往往就在这里。

RustFS 从编译期关掉它，等于把不确定性提前消除。这个决策的成本是放弃 THP 可能带来的 TLB 收益，换来的是可预测的内存曲线和背压判断。对对象存储这种需要精确控制内存的服务，这笔账划算。

如果你没法在编译期控制，至少在部署脚本里检查宿主机设置：

```bash
cat /sys/kernel/mm/transparent_hugepage/enabled
```

输出里 `always` 被中括号选中，就要警惕。

## 坑四：override feature 的平台差异

crate 的 features 列表里有一项：

| Feature | 作用 |
| --- | --- |
| `override` | 在非 Windows 平台覆盖系统 malloc/free |
| `no_thp` | 关闭透明大页 |
| `secure` | 元数据保护页、释放检查、随机化空闲链表（MI_SECURE=4） |
| `debug` | 开启 mimalloc 调试检查 |
| `debug_in_debug` | Cargo debug 构建自动开 debug |
| `local_dynamic_tls` | 使用 local-dynamic TLS 模型 |
| `no_profile` | 编译掉分配采样和自动 pprof 启动 |

`override` 的措辞很关键，非 Windows 平台。这意味着部分 C 依赖的分配要被 mimalloc 接管，需要这个 feature。上一篇提到 jemalloc 因为默认符号前缀，导致 zstd 这类 C 库的分配绕过统计。mimalloc 这里的 `override` 解决的是同类问题，但只在非 Windows 生效。

Windows 平台要单独处理。RustFS 在 `main.rs` 里给 Windows 留了专门的分支，用系统分配器套 `CountingAllocator`：

```rust
#[cfg(all(feature = "hotpath", feature = "hotpath-alloc", target_os = "windows"))]
#[global_allocator]
static GLOBAL: hotpath::CountingAllocator<std::alloc::System> =
    hotpath::CountingAllocator::with(std::alloc::System);
```

这段代码背后是个务实判断：与其在 Windows 上跟 override 机制较劲，不如用稳妥的系统分配器，同时保留诊断能力。跨平台项目里，这种「主平台优化、次平台保底」的策略很常见。

`secure` feature 也要留意。它把 MI_SECURE 开到 4，引入保护页和释放检查，安全性强但会拖慢性能。生产环境要不要开，得看你的威胁模型。

## 坑五：V3 的 size 契约与地址查询陷阱

V3 暴露了一批快速路径 API，`malloc_csize`、`zalloc_csize`、`free_csize_nonnull`、`free_small` 等等。名字里的 csize 指的是 constant size，调用时已知分配大小。

快是有代价的。文档反复强调几个契约：

1. 指针必须来自 mimalloc。
2. 释放时传的 size 必须和原始分配一致。
3. `free_small_local_nonnull` 还要求小页仍由调用线程持有。

第三条最容易踩。文档写得很细：

> Allocation on this thread alone does not establish this: collection or heap deletion can abandon pages.

在这条线程上分配过，不代表页现在还归这条线程。发生过 collection 或 heap 删除，页就可能被抛弃。拿这个前提去释放，等于赌运气。所以文档明确说，不要把它用在任意 `GlobalAlloc` 或跨线程释放上。

RustFS 的包装层用的是 `free_csize_nonnull`，没用更激进的 local 版本，守住了边界。它传的 `layout.size()` 原样来自 `GlobalAlloc` 的契约，和分配时一致。

还有一组容易误用的 API：`ArenaId::contains(ptr)` 和 `ArenaId::area()`。文档特别标注，`area()` 返回的区间包含分配器元数据和可能未提交的页，结果不能当 Rust slice 用，也不能当分配结果去释放。这是底层内省接口，用错就是内存安全漏洞。

另外，`MiMalloc::expand` 可以原地扩展块而不移动指针，但启用 padding 的构建可能拒绝请求。`rezalloc` 系列要求原始块是零初始化的，成功时保证新增部分也是零。这些语义和标准的 `realloc` 不同，迁移代码时要逐条核对。

## 一张清单收尾

五个坑的本质，可以归成三类问题。

| 类别 | 典型坑 | 防线 |
| --- | --- | --- |
| 配置时序 | option setter 非原子、default 与 set 混淆 | 放进程入口，用 default 留运维出口 |
| 平台差异 | THP、override 的 Windows 限制 | 编译期 feature 加平台分支 |
| API 契约 | size 一致、页所有权、地址区间误用 | 守住文档标注的 unsafe 前提 |

mimalloc V3 的性能提升是实打实的，它把这些提升做成了需要调用方自己维护的契约。Rust 的 unsafe 在这套体系里承担了标记边界的职责，编译器管不到的部分，全写在文档和注释里。

读源码时最值得学的，是 RustFS 对边界的态度。每个 unsafe 块都有 SAFETY 注释，每个平台分支都有理由，每个 option 都选了合适的 setter。这些细节组合起来，才是一套能上生产的分配器方案。

下一篇我们换个方向，看 V3 提供了哪些可观测与调优能力，以及怎么在不改代码的前提下把分配行为看清楚。

---

参考资料：

- rustfs-mimalloc 0.7.4 API 文档（docs.rs），MiMalloc 结构体的 option 系列方法说明
- rustfs-mimalloc README 的 Migration from 0.5 章节
- RustFS 源码 `rustfs/src/main.rs`、`rustfs/Cargo.toml`

关注 Rust 实战学习，持续拿下 Rust 工程里的硬骨头。
