# Rust 服务的内存天花板：三种背压方案与两个隐藏陷阱

LLM 把内存价格推高之后，内存不再是随便挥霍的资源。物理量有限，进程一旦把它吃满，内核要么开始变慢，要么直接调用 OOM killer 杀掉进程。你精心维护的服务，就这样在一次流量高峰里消失。

在 Kubernetes 里，我们习惯用 cgroup 给 Pod 加 CPU 和内存限制。今天只聊内存，CPU 限制是另一个话题。

问题来了：怎么让一个服务在快要撑爆内存的时候主动慢下来，把主动权握在自己手里？这就是内存背压，英文叫 memory backpressure。它指的是系统通过推迟新任务或主动降速，把内存用量压在一条阈值线以下。

方案不止一种，取决于语言、系统形态和程序架构。这篇我们聚焦 Rust，把三种可落地的方案讲透，再分享两个能把人绕晕的实战陷阱。

## 先搞清楚：哪些内存能管，哪些管不了

内核用 cgroup 的 `memory.max` 强制限额，通过 `memory.current` 暴露当前用量。被计入的东西很多：进程的匿名内存、读写或 mmap 的文件页缓存、以及内核代 allocations 的内存（比如 socket 缓冲区和页表）。Swap 单独算，走 `memory.swap.max`。

撞到上限时，内核先回收能回收的，主要是干净的页缓存，实在不行才请出 OOM killer。

Kubernetes 在上面又加了一层。节点内存吃紧时，kubelet 会按 Pod 的 working set 排序驱逐。working set 等于 `memory.current` 减去不活跃、容易回收的文件页。注意一个反直觉的点：容器超过自己的限额不会被驱逐，它会被内核 OOM killer 直接杀掉。

本文关注的是进程的 RSS（Resident Set Size），也就是当前真正在物理内存里的页。它包含可回收的文件映射页，也包含匿名内存。只有后者才是麻烦，因为内核不 swap 就没法丢掉它。RSS 大致由这些部分构成：

1. 程序指令。这些页由可执行文件支撑，内核可以丢掉，需要时再读回来。
2. 静态段。只读数据同样由文件支撑，可变的 `.data` 和 `.bss` 一旦被写入就变成匿名内存。
3. 线程栈。Rust 标准库默认每个线程预留 2 MiB，主线程通常 8 MiB。只有真正触碰到的页才算进 RSS。
4. mmap 文件的驻留页。同样由文件支撑，可回收。
5. 进程通过 malloc 动态分配的内存，也就是堆。

五种里面，真正可控的只有第五种。下面三个方案都只针对堆内存，其余部分当作需要测量的固定开销，或者随负载线性增长的开销。

## 两个贯穿全文的示例系统

为了让方案有落点，先设定两个典型系统。

第一个是在线 ingestion HTTP 服务，位于数据处理流水线的最前端。它属于 push 模型，请求通过网络推过来。一旦接收不了，就回 `503` 并带上 `Retry-After` 头。

第二个是流处理系统，在 Kafka 或 NATS 后面做 CPU 和内存密集的计算。它属于 pull 模型，下游只在自己有空时才去拉新任务，空窗期让流本身充当缓冲区。

两者的差别，本质是协作式背压和非协作式背压。push 模型_期待_客户端遵守 `Retry-After`，但客户端完全可以无视它。pull 模型不依赖任何对他人行为的期待。记住这个区别，后面选型时会用到。

## 方案一：间接限界，把负载和并发都卡住

这是最容易上手的一种，而且和语言无关。思路是限制两件事：单个请求能带进来的负载，以及同时能处理的请求数量。

第一件事要找一个随负载线性增长的指标，对这个 HTTP 服务来说就是请求体大小。第二件事用信号量控制并发上限。

如果你的系统实现了 tower 的 `Service` trait（为了生态集成，我强烈建议这么做），可以直接用 concurrency limit layer，并把并发上限做成配置项。当内存分配主要来自请求处理时，这通常是最省事的解法。

看一个用 tower layer 给 axum 服务加限界的实现：

```rust
const MAX_CONCURRENT_REQUESTS: usize = 1000;
const MAX_BODY_SIZE: usize = 5 * 1024 * 1024;

#[tokio::main]
async fn main() {
    let app = Router::new().route("/ingest", post(ingest)).layer(
        ServiceBuilder::new()
            // 过载时回 503 + Retry-After
            .layer(HandleErrorLayer::new(|_: BoxError| async {
                (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, "1")])
            }))
            // 没有空位时直接拒绝，而不是排队
            .load_shed()
            // 所有路由共用一个信号量
            .layer(GlobalConcurrencyLimitLayer::new(MAX_CONCURRENT_REQUESTS))
            // 先解压，让限额作用在解压后的大小上
            .layer(RequestDecompressionLayer::new())
            .layer(RequestBodyLimitLayer::new(MAX_BODY_SIZE))
            // 禁用 axum 默认的 2 MiB 限制，否则会盖掉我们的设置
            .layer(DefaultBodyLimit::disable()),
    );

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn ingest(body: Bytes) -> StatusCode {
    // 每个请求最多缓冲 MAX_BODY_SIZE 字节
    let _ = body;
    StatusCode::ACCEPTED
}
```

这里有几个细节值得单独拎出来。`load_shed()` 让服务在满负荷时直接拒绝，避免请求堆积成新的内存负担。解压层必须放在体积限制层前面，否则限额量的是压缩包，解压后可能膨胀成几倍。`DefaultBodyLimit::disable()` 也不能漏，axum 自带的 2 MiB 默认值会把你的设置盖掉。

再看 pull 模型下的 NATS JetStream 消费者。这里把限界放在流这侧：

```rust
const MAX_CONCURRENT_EVENTS: usize = 8;
const MAX_EVENT_SIZE: usize = 512 * 1024;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let js = jetstream::new(async_nats::connect("localhost:4222").await?);

    let stream = js
        .get_or_create_stream(stream::Config {
            name: "EVENTS".into(),
            subjects: vec!["events.>".into()],
            // 限制单条消息大小，超限的直接在发布端被拒
            max_message_size: MAX_EVENT_SIZE as i32,
            ..Default::default()
        })
        .await?;

    let consumer = stream
        .get_or_create_consumer("processor", pull::Config {
            durable_name: Some("processor".into()),
            // 服务端限界：未确认的消息绝不超过这个数
            max_ack_pending: 2 * MAX_CONCURRENT_EVENTS as i64,
            ..Default::default()
        })
        .await?;

    consumer
        .stream()
        // 限制预取缓冲（默认 200 条，且没有字节上限）
        .max_messages_per_batch(MAX_CONCURRENT_EVENTS)
        .max_bytes_per_batch(MAX_CONCURRENT_EVENTS * MAX_EVENT_SIZE)
        .messages()
        .await?
        .take_until(tokio::signal::ctrl_c())
        // 有事件没处理完之前，不再拉取流
        .for_each_concurrent(MAX_CONCURRENT_EVENTS, |msg| async move {
            let Ok(msg) = msg else { return };
            process(&msg.payload).await;
            let _ = msg.ack().await;
        })
        .await;

    Ok(())
}

async fn process(_payload: &[u8]) {
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
}
```

`max_ack_pending` 是服务端限界，保证投递给你而未确认的事件有上限。`max_bytes_per_batch` 则给客户端的预取缓冲加了字节约束，默认配置只有条数限制，没有字节限制，这一点很容易被忽略。

### 容量规划与坑

有了限制手段，还得调参数。方法是把你选的指标拿去和真实内存用量对照，得出一条规则。这个过程里会踩几个坑。

你得按最坏情况规划。上面的服务，5 MB 请求体乘以 1000 并发，意味着要预留最多 5 GB 内存。而实际上大多数请求体可能只有 1 MB。账按上限算，钱按闲置花。

其他分配没被计入。分配器开销、内存碎片都漏在外面，需要手动留出余量。而且影响因素可能和请求完全无关，比如 CPU 线程数、tokio 拉起的 blocking 线程数、用的分配器、操作系统等等。

## 方案二：字节预算，约束字节而不是任务数

容量规划的复杂度和那些坑，根源都在单请求负载上。并发上限本身很好规划。于是有了字节预算：约束一个任务能占用多少字节，而不是同时跑多少个任务。

最简单的字节预算，是一个每字节一个 permit 的信号量。每个请求按自己的体积预留。给 1 GiB 预算，照样能并行为 1000 个 1 MiB 的请求，不需要为最坏情况预留 5 GiB。

看 axum 里的实现：

```rust
const MAX_BODY_SIZE: usize = 5 * 1024 * 1024;
const BYTE_BUDGET: usize = 1024 * 1024 * 1024;

/// 每字节一个 permit，所有请求共享
static BUDGET: Semaphore = Semaphore::const_new(BYTE_BUDGET);

/// 从预算里预留体积，预算耗尽就回 503。
/// 用 .layer(middleware::from_fn(byte_budget)) 挂到路由上。
async fn byte_budget(req: Request, next: Next) -> Response {
    let size = req
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse().ok())
        // 没有 Content-Length（分块传输）时，按最坏情况预留
        .unwrap_or(MAX_BODY_SIZE)
        .min(MAX_BODY_SIZE);

    let Ok(_permit) = BUDGET.try_acquire_many(size as u32) else {
        return (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, "1")]).into_response();
    };
    // permit 被 drop 时，字节自动归还
    next.run(req).await
}
```

有个坑要提醒：压缩过的请求体要小心。`Content-Length` 记录的是压缩后的大小，预算会因此低估。前面那个 NATS 消费者其实已经有了字节预算，`max_bytes_per_batch` 就是在字节层面约束预取缓冲。

还可以更进一步，直接约束分配出来的内存本身，用内存 arena 或自定义分配器。它最大的好处是能更精细地定制系统行为，也更清楚自己到底在约束什么。触及内存边界时，你可以选择不同的动作：如果是临时性的有界缓冲区，就把处理过的数据赶紧冲出去；或者干脆拒绝新进来的数据。对临时缓冲区，bumpalo 的 arena 有 `set_allocation_limit`。想看真实世界的例子，可以看 DataFusion 的 `MemoryPool`：算子在分配前先预留字节，预留失败就 spill 到磁盘。

代价是配置负担更重，运维要调多个限制，还得理解它们之间的相互作用。它也不是放之四海皆准。很多服务的分配来自第三方库，而如今支持自定义分配器、或者纯基于 arena 的 crate 非常少见。有些工作负载根本塞不进有界 arena 模型。allocator trait 直到 Rust 1.100 才稳定，目前只有 `Vec` 和 `Box` 支持它。

## 方案三：全局限界，jemalloc 与那两个陷阱

很多带垃圾回收的语言都有全局内存约束机制，走的是尽力而为的套路。到了阈值，GC 就开始激进回收，代价是更多停顿。Go 有 `GOMEMLIMIT`，Java 有 `MaxRAMPercentage`。Rust 这种自己管内存的语言，没有对应的标准机制。

退路是自定义分配器，让它吐出堆用量的统计。这类分配器通常声明为全局。最基础的做法是包一层，跟踪当前分配量：

```rust
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// 包装系统分配器，统计当前分配的字节数
struct CountingAlloc;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            ALLOCATED.fetch_add(layout.size(), Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
        ALLOCATED.fetch_sub(layout.size(), Relaxed);
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;
```

不过已分配内存并不是最有代表性的指标，我们能做得更好。

### 用 jemalloc 采集指标

jemalloc 是 Jason Evans 最初为 FreeBSD libc 写的通用分配器，现在由 Meta 维护。它功能相当完整，性能和同类持平，对我们最大的价值是暴露了大量内存统计，而 `tikv-jemalloc-ctl` crate 让 Rust 读这些统计变得容易。Rust 绑定和开箱即用的 crate 由 TiKV 组织维护在 `tikv-jemallocator`。

第一步，用 OpenTelemetry 高效采集指标。jemalloc 的统计不会自动更新，得调用 `epoch::advance()` 主动推进。这个操作相当贵，后面细说，所以不能每个请求都调一次。

项目用 OpenTelemetry SDK 把数据导出到指标后端（这里是 VictoriaMetrics），前端用 Grafana。指标导出间隔远大于 advance 的调用间隔（60 秒对 1 秒），所以还要在每个采集窗口里记录最小值和最大值，才能看到尖峰。

先定义一个 `Sample` 结构，跟踪上次读数和窗口内的极值：

```rust
#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

static ALLOCATED: Sample = Sample::new();
static ACTIVE:    Sample = Sample::new();
static RESIDENT:  Sample = Sample::new();
static RETAINED:  Sample = Sample::new();

/// 自上次采集以来，某个 jemalloc 统计量的最新值、最小值和最大值
struct Sample {
    last: AtomicU64,
    min:  AtomicU64,
    max:  AtomicU64,
}

impl Sample {
    const fn new() -> Self {
        Self {
            last: AtomicU64::new(0),
            min:  AtomicU64::new(u64::MAX),
            max:  AtomicU64::new(0),
        }
    }

    fn record(&self, value: Result<usize, tikv_jemalloc_ctl::Error>) {
        if let Ok(value) = value {
            self.last.store(value as u64, Relaxed);
            self.min.fetch_min(value as u64, Relaxed);
            self.max.fetch_max(value as u64, Relaxed);
        }
    }

    /// 读出极值并复位，供下一个窗口使用。
    /// 窗口内若没有采样，就回退到最新值。
    fn take(&self, extremum: &AtomicU64, empty: u64) -> u64 {
        match extremum.swap(empty, Relaxed) {
            v if v == empty => self.last.load(Relaxed),
            v => v,
        }
    }

    /// 导出 name、name.min 和 name.max 三个 gauge
    fn register(&'static self, name: &str) {
        let meter = global::meter("my-service");
        let gauge = |name: String, read: fn(&Sample) -> u64| {
            meter
                .u64_observable_gauge(name)
                .with_unit("By")
                .with_callback(move |obs| obs.observe(read(self), &[]))
                .build();
        };
        gauge(name.to_owned(), |s| s.last.load(Relaxed));
        gauge(format!("{name}.min"), |s| s.take(&s.min, u64::MAX));
        gauge(format!("{name}.max"), |s| s.take(&s.max, 0));
    }
}
```

然后每秒采样一次 jemalloc，频率远高于指标导出，这样 min/max 就能捕捉到两次导出之间的尖峰：

```rust
/// 每秒采样，让 min/max gauge 抓住两次采集之间的峰值
async fn sample_jemalloc() {
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    loop {
        interval.tick().await;
        // jemalloc 缓存了统计，推进 epoch 才能刷新
        if epoch::advance().is_ok() {
            ALLOCATED.record(stats::allocated::read());
            ACTIVE.record(stats::active::read());
            RESIDENT.record(stats::resident::read());
            RETAINED.record(stats::retained::read());
        }
    }
}
```

第二步，在变化的负载下测量这些指标，判断哪些最有代表性。第三步，发现一个都不像，然后开始怀疑人生。

### 两个让人怀疑人生的陷阱

如果读到这里，你也许能避开这两个坑。

第一个坑，jemallocator crate 默认使用带前缀的符号，所以不会覆盖最终二进制里的 malloc 系列函数。一旦你有 zstd 这类 C 依赖做压缩解压，它们会继续用默认的 libc 分配器。问题在于 zstd 自己的分配不会被 jemalloc 统计，你的用量估算就废了。解决办法是在 `Cargo.toml` 里打开 `unprefixed_malloc_on_supported_platforms` 这个 feature。

第二个坑更隐蔽，元凶是 THP（Transparent Huge Pages，透明大页）。这个 Linux 特性在操作系统层面默认可能是开着的。它会自动分配比申请尺寸更大的页，并把之前分配的小页重新映射过去。后果是内存用量可能暴涨，一个 4 KiB 的分配被搬到一个 2 MiB 的页上。更要命的是，这部分不会被 jemalloc 记为 resident。

只有宿主机设置是 `always` 时才会触发，可以用下面的命令查：

```bash
cat /sys/kernel/mm/transparent_hugepage/enabled
```

还有个现象能佐证：即使流量已经小下去，RSS 也不降，因为它大部分由大页构成。最好的解法是用 `madvise` syscall，在分配器的内存上关掉这个特性。如果你指定 `MALLOC_CONF=thp:never`，jemalloc 会自动对自己的映射这么做。没开 unprefixed feature 时，对应的变量是 `_RJEM_MALLOC_CONF`。THP 还会引发很多别的意外问题，而且只对特定工作负载有好处，强烈建议读一读 Redis 关于透明大页的文档。

### resident 才是那个对的指标

jemalloc 提供很多指标：allocated、active、resident、retained。问题不在于哪个能和操作系统看到的 RSS 或 working set 对上，答案是哪一个都对不上。能做的是测出每个指标相对 RSS 的变化趋势，然后拟合出一条公式。

把上面两个参数改对之后重新测，最有代表性的指标清楚地指向 resident。这并不意外。resident 是最接近操作系统视角的指标，它把分配、分配器开销、碎片和等待清除的脏页都算进去了。当然，还是建议你看看 jemalloc 还有哪些指标，判断有没有更契合自己程序的。多数情况下规则是线性函数：

```text
MAX_MEMORY = (limit - base) * factor
```

`base` 用来抵消线程栈、程序二进制和静态段。`factor` 是安全边际，在上面那套系统里取 0.75。

带着 `MALLOC_CONF=thp:never` 和 `unprefixed_malloc_on_supported_platforms` 重新灰度，会看到 RSS 明显下降。更重要的是，它现在和 resident 指标的曲线形状对上了。

接着跑两次 ingestion 压测，验证 resident 是否随 RSS 线性变化。结果显示，resident 是最合适的指标。作为对比，allocated 虽然形状一致，但涨幅小得多，涨了约 30 MiB，resident 涨了约 100 MiB。原因在于释放的内存不会立刻还给系统，它留在脏页里，算 resident，不算 allocated。

### 第四步：拿 resident 做背压

`MAX_MEMORY` 来自上面的公式。那个 0.75 的边际不能省，因为 resident 是滞后信号。它每秒采样一次，两次采样之间内存还在涨，边际要吸收这部分增长。

它降下来也慢。释放的内存留在脏页里，直到 jemalloc 清理。所以负载过去之后，服务还会拒绝请求一小会儿。

对着 resident 做背压的实现：

```rust
/// 只要 jemalloc 占用的 resident 超过 MAX_MEMORY，就回 503 + Retry-After
async fn memory_limiter(req: Request, next: Next) -> Response {
    if RESIDENT.last.load(Relaxed) > MAX_MEMORY {
        return (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, "1")]).into_response();
    }
    next.run(req).await
}

async fn ingest(body: Bytes) -> StatusCode {
    let _ = body;
    // 校验并转发到下游...
    StatusCode::ACCEPTED
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 配置 OTEL SDK 和 jemalloc
    let app = Router::new()
        .route("/ingest", post(ingest))
        // 加上内存限界层
        .layer(middleware::from_fn(memory_limiter));
    Ok(())
}
```

同一套判断用在 pull 消费者上也成立。resident 超过 `MAX_MEMORY` 时，它停下不再拉新事件，这期间由流来充当缓冲。

### 顺带说说指标本身的性能

调用 `epoch::advance()` 刷新 jemalloc 指标时，实际上会遍历每一个内存 arena。jemalloc 用多个 arena 来减少碎片和锁竞争，用 `narenas` 参数控制，默认每个 CPU 线程 4 个。

这里有个大坑。jemalloc 通过 `sched_getaffinity` 获取 CPU 线程数，它不看 cgroup。在一台 64 核的宿主机上，即使你的 CPU 限额只有 1，`narenas` 也会是 256。上线前务必确认这一点。

## 结论：三种方案怎么选

| 方案 | 约束什么 | 硬限界 | 主要成本 |
| --- | --- | --- | --- |
| 间接限界 | 请求数 × 最大体积 | 是 | 按最坏情况规划 |
| 字节预算 | 任务持有的字节 | 是 | 旋钮更多，crate 支持少 |
| 全局限界 | 整个堆 | 否，反应式 | 测量并调优分配器 |

间接限界最容易搭，代价是按最坏情况规划。全局分配器方案最容易运维，一个限制管住所有分配，通常也是我第一个伸手去拿的方案。当字节预算更契合目标系统，或者你需要精细控制（分别调各个组件，而不是套一个全局上限）时，再退回到它。三者不互斥，需要时可以组合。

要记住全局限界是反应式的，不是硬限界。突发流量一旦冲过安全边际就兜不住，所以后面最好再挂一层并发限制。无论选哪个，都要评估对你自己工作负载的性能影响。

内存这条线，终究要自己给自己画好。

---

原文作者 Théodore，发表于 2026 年 11 月 22 日。本文在翻译基础上做了要点提炼与工程解读，代码与结论版权归原作者所有。

关注 Rust 实战学习，持续拿下 Rust 工程里的硬骨头。
