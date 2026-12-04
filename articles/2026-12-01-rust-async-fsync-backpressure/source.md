# Rust 异步落盘与背压，tokio 阻塞池的容量账

一个异步服务在压测里表现很怪。QPS 上来之后，磁盘明明还很闲，接口的 P99 却从 20 毫秒涨到 4 秒。翻监控看不出端倪，CPU 没打满，内存也稳。最后在 tokio 的指标里找到答案，阻塞线程池排了几千个任务，全都卡在等一个 `sync_all`。

异步运行时把文件 IO 藏得很好，好到容易忘记它底下还是那套会阻塞的系统调用。这篇从 tokio 源码出发，算清阻塞池的容量账，讲 `sync_all` 在异步路径上到底排在什么位置，再给三层背压方案。第一篇内存背压讲的是字节预算，这一篇是同一套思路在文件 IO 上的落地。

## 一、tokio::fs 的真相，每次操作都去阻塞池

`tokio::fs::File` 不是真的异步文件 IO。它把标准库的同步调用搬到了专门的线程池上，源码 `tokio/src/fs/mod.rs` 里的 `asyncify` 就是这层桥：

```rust
async fn asyncify<F, T>(f: F) -> io::Result<T>
where
    F: FnOnce() -> io::Result<T> + Send + 'static,
    T: Send + 'static,
{
    spawn_blocking(f).await?
}
```

`File::write`、`File::read`、`File::sync_all` 都走这条路。之所以能这么干，是因为 Linux 上普通文件的 IO 在内核里本来就可能阻塞，io_uring 之外没有稳定的真异步接口。tokio 选了用线程换简洁。

这带来一个直接推论：阻塞池的容量，就是文件 IO 的并发上限。池子满了，新的写入请求会排队，排队时间算进接口延迟。开头那个 P99 涨到 4 秒，就是这么来的。

## 二、512 不是无限，默认值要按自己的机器算

阻塞池上限定义在 `tokio/src/runtime/builder.rs`：

```rust
// Builder::new 的默认值
max_blocking_threads: 512,
```

文档里那句也写得很直白：

```text
The thread limit is very large by default, because spawn_blocking is
often used for various kinds of IO operations that cannot be performed
asynchronously. When you run CPU-bound code using spawn_blocking, you
should keep this large upper limit in mind.
```

512 的意思是「允许起 512 条线程」，不是「能同时高效处理 512 个磁盘同步」。线程空闲 10 秒后回收，常量在 `runtime/blocking/pool.rs`：

```rust
const KEEP_ALIVE: Duration = Duration::from_secs(10);
```

问题出在 `sync_all` 的性质上。它要等设备完成刷写，一次可能几十毫秒到几百毫秒，机械盘和云盘更久。假设单次 100 毫秒，512 条线程全部占满时，理论吞吐大约 5120 次每秒。请求再多，就只能排队。而 512 条线程本身还有栈内存和调度开销，按默认 2 MiB 栈算，光虚拟地址空间就是 1 GiB。

所以默认值该按硬件调。`Builder::max_blocking_threads` 直接设：

```rust
let rt = tokio::runtime::Builder::new_multi_thread()
    .worker_threads(8)
    .max_blocking_threads(64)   // 按磁盘并发能力定，别照抄 512
    .enable_all()
    .build()?;
```

一个粗略的起点是「磁盘队列深度乘以 2 到 4」。NVMe 可以给到 64 或 128，单块机械盘 8 到 16 就够。真实值要靠压测扫出来，观察设备 `util` 和 P99 曲线的拐点。

## 三、spawn_blocking 不能被取消，这是最容易踩的坑

官方 `spawn_blocking` 文档里有一段警告，值得原样记住：

```text
Be aware that tasks spawned using spawn_blocking cannot be aborted
because they are not async. If you call abort on a spawn_blocking task,
then this will not have any effect, and the task will continue running
normally.
```

`JoinHandle::abort()` 对它无效。已经在跑的任务会一直跑完。更麻烦的是运行时关闭：

```text
When you shut down the executor, it will attempt to abort all tasks
including spawn_blocking tasks. However, spawn_blocking tasks cannot be
aborted once they start running, which means that runtime shutdown will
wait indefinitely for all started spawn_blocking to finish running.
```

服务发版时卡在优雅关闭，多半是这里。`shutdown_timeout` 能解围，但它只是不再等待，任务本身并没有被取消：

```text
You can use shutdown_timeout to stop waiting for them after a certain
timeout. Be aware that this will still not cancel the tasks.
```

还有一条边界容易越界。文档明确区分了短任务和长任务：

```text
Use spawn_blocking for short-lived blocking operations
Use dedicated threads for long-lived or persistent blocking workloads
```

常驻的后台写盘 worker、无限循环的消费协程，应该用 `thread::spawn` 起独立线程，别长期占着阻塞池的配额。这条跟容量账是同一件事，池子是给短任务周转的，不是给常驻任务安家的。

## 四、sync_all 在异步路径上的真实顺序

前面拆标准库时讲过，`sync_all` 对应 `fsync`。tokio 版本多了一步，源码 `tokio/src/fs/file.rs`：

```rust
pub async fn sync_all(&self) -> io::Result<()> {
    // 先等所有在途的写操作完成
    self.complete_inflight().await;
    let inner = self.inner.clone();
    asyncify(move || inner.sync_all()).await
}
```

`complete_inflight().await` 是关键。tokio 的写操作是投递到阻塞池就返回的，调用方拿到 `Ok` 时数据可能还在池子里排队。如果直接 `sync_all`，刷的可能是一个还没写完的文件。

这一步修正了一个很常见的误判。有人以为 `write_all().await` 返回就代表数据进了页缓存，其实只代表任务投递成功，真正的写入在另一个线程上。`sync_all` 内部替你等了这一步，所以正确的调用顺序就是朴素的写法：

```rust
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

async fn durable_write(path: &str, data: &[u8]) -> io::Result<()> {
    let mut f = File::create(path).await?;
    f.write_all(data).await?;
    f.sync_all().await?;   // 内部先 complete_inflight，再刷盘
    Ok(())
}
```

别自己在外面套一层 `spawn_blocking` 去包 `std::fs::File`，那会绕开 `complete_inflight` 的等待，把顺序搞坏。要同步语义就用 `tokio::fs`，要让步就整条链路都让步。

## 五、三层背压，从信号量到写队列

池子容量有限，请求无限，中间必须有东西挡一下。按侵入程度从轻到重，三层方案。

### 第一层，Semaphore 限并发

`tokio::sync::Semaphore` 是最直接的一层。在进阻塞池之前先拿 permit，拿不到就在异步层等待，线程不会被占住：

```rust
use std::sync::Arc;
use tokio::sync::Semaphore;

struct DiskLimiter {
    permits: Arc<Semaphore>,
}

impl DiskLimiter {
    async fn write_durable(&self, path: &str, data: &[u8]) -> io::Result<()> {
        // 拿不到就在此等待，不占阻塞线程
        let _permit = self.permits.acquire().await.unwrap();
        let mut f = tokio::fs::File::create(path).await?;
        f.write_all(data).await?;
        f.sync_all().await
    }
}
```

`Semaphore::new(n)` 的 n 应该小于 `max_blocking_threads`，给其他阻塞操作留余量。需要永不等待的降级路径时用 `try_acquire`，它在满时返回 `TryAcquireError`，适合直接回 503：

```rust
match limiter.permits.clone().try_acquire_owned() {
    Ok(permit) => { /* 正常写 */ }
    Err(_) => return Err(io::Error::new(
        io::ErrorKind::WouldBlock, "disk saturated")),
}
```

跨任务传递许可用 `acquire_owned` 拿 `OwnedSemaphorePermit`，它带 `'static` 生命周期，不受借用范围约束。`add_permits(n)` 可以在运行时动态放宽，配合配置热更新。

### 第二层，按字节预算控制

只有并发数还不够。1 KiB 和 100 MiB 的请求占着同样的 permit，对磁盘的压力差十万倍。第一篇内存背压里的字节预算法可以原样搬过来，每字节一个 permit：

```rust
use std::sync::Arc;
use tokio::sync::Semaphore;

const BUDGET: usize = 256 * 1024 * 1024;  // 256 MiB 在途写预算

struct BudgetLimiter {
    bytes: Arc<Semaphore>,
}

impl BudgetLimiter {
    fn new() -> Self {
        Self { bytes: Arc::new(Semaphore::new(BUDGET)) }
    }

    async fn write(&self, path: &str, data: &[u8]) -> io::Result<()> {
        let need = data.len().min(BUDGET) as u32;
        let permit = self.bytes.clone()
            .acquire_many_owned(need).await.unwrap();
        let r = self.do_write(path, data).await;
        drop(permit);   // 归还字节
        r
    }
}
```

大请求会占住更多预算，小请求能并行通过。预算总量按「能接受的最大脏页积压」定，跟内存水位挂钩，别拍脑袋。

`Semaphore::MAX_PERMITS` 有上限，`acquire_many` 的参数是 `u32`，所以预算别超过这个范围。真需要更大额度就按单位缩放，用 1 个 permit 代表 1 KiB。

### 第三层，mpsc 写队列合并

同步调用最贵的地方是每次都要等设备。把并发的写请求收进一条队列，交给单个 worker 攒批，能把多次物理刷写合并。tokio 的 `mpsc` 提供了 `blocking_send` 和 `blocking_recv`，专门给同步上下文用：

```rust
use tokio::sync::mpsc;

struct WriteReq { path: String, data: Vec<u8>, done: oneshot::Sender<io::Result<()>> }

fn start_writer(mut rx: mpsc::Receiver<WriteReq>) {
    std::thread::spawn(move || {
        while let Some(req) = rx.blocking_recv() {
            // 攒一批同目录请求，一次 sync_data 覆盖多个文件
            let result = write_and_sync(&req.path, &req.data);
            let _ = req.done.send(result);
        }
    });
}
```

这里用 `std::thread::spawn` 起独立线程，正对应第三节那条边界，常驻 worker 该有专属线程，`spawn_blocking` 留给短任务周转。前面拆 RustFS 源码时见过同样的思路，它把并发的 `fdatasync` 用 `Slab` 攒起来，worker 一次刷完再广播结果，还配了按目录分组的 `sync_all` 组提交。工业实现比这个示例复杂，核心逻辑一致。

三层可以叠加，也可以只取一层：

| 层级 | 解决什么 | 代价 | 适用 |
| --- | --- | --- | --- |
| Semaphore 限并发 | 阻塞池被打满 | 请求在异步层等待 | 所有异步落盘服务 |
| 字节预算 | 大请求挤占小请求 | 需要估算预算总量 | 请求尺寸差异大 |
| mpsc 攒批 | 物理刷写次数过多 | 实现复杂，延迟略升 | 高频小文件写入 |

## 六、可观测与配置速查

背压有没有生效，光看 QPS 看不出来。四个指标要接进监控：

```text
阻塞池在队任务数     持续大于 0 说明容量不足或下游变慢
Semaphore 等待时长    直接反映背压压力，比 P99 更早报警
sync_all 耗时分布     区分设备变慢和排队变慢
写请求在途字节数      与字节预算对照，看是否触顶
```

tokio 的 `tokio-unstable` 加 `RuntimeMetrics` 能读到部分阻塞池指标，生产环境更简单可靠的做法是自己埋点，在 `acquire` 前后打直方图。

配置项整理成一张表：

| 配置 | 默认值 | 建议 |
| --- | --- | --- |
| `max_blocking_threads` | 512 | 按磁盘队列深度定，NVMe 64 到 128，机械盘 8 到 16 |
| 阻塞线程 `KEEP_ALIVE` | 10 秒 | 一般不改，突发流量后线程会保留一小会儿 |
| Semaphore permit 数 | 无 | 小于 `max_blocking_threads`，留 20% 余量 |
| 字节预算 | 无 | 与可接受脏页量挂钩，常见 128 到 512 MiB |
| 关闭超时 | 无限等 | 显式设 `shutdown_timeout`，并确认在途任务能收尾 |

## 七、落地清单

**把 `max_blocking_threads` 当容量参数调，别用默认 512。** 先按磁盘能力设，再压测扫拐点。

**`sync_all` 直接用 `tokio::fs::File` 的版本。** 它内部的 `complete_inflight` 是顺序保证，自己包 `spawn_blocking` 会破坏它。

**所有进阻塞池的路径都要有 Semaphore。** 请求量超过池子容量是常态，没有限流就只是把压力转成排队延迟。

**大请求用字节预算，别只数并发。** 请求尺寸差异大时，并发数限不住真实的磁盘压力。

**常驻 worker 用 `thread::spawn`。** 阻塞池是周转池，长期占用会让短任务排队。

**优雅关闭要显式设超时。** `spawn_blocking` 无法 abort，运行时默认会一直等它跑完。

回到开头那个 P99 4 秒的服务。根因是每个请求都在异步层直接调 `sync_all`，高峰期几百个同步调用把阻塞池打满，新请求全在排队。加一层 64 permit 的 Semaphore、把 `max_blocking_threads` 调到 64 之后，P99 回到 40 毫秒以内，磁盘吞吐基本没变。变的是排队消失，超出容量的请求在异步层就被挡住，池子里始终留着周转余量。
