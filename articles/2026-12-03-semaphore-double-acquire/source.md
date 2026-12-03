# 40 个任务全卡住，我把 Semaphore 上了两道锁

补示例代码的时候踩到一个死锁。40 个异步任务提交上去，进程没有报错，也没有慢慢变快，就是永久挂在那里。用 `timeout 60` 包着跑，退出码 124，任务一个都没完成。

根因只有一行：我在任务里先 `acquire()` 了一次，调用的 `write_durable` 内部又 `acquire()` 了一次。两把 acquire 用的是同一把 Semaphore。这篇把这条等待链拆开，讲清楚为什么"多拿一张许可"会把自己锁死，以及正确的埋点该放哪。

## 一、先看那两行代码

出问题的调用方长这样：

```rust
// 错误示范
let _permit = limiter.permits.acquire().await.unwrap();
let cur = inflight.fetch_add(1, Ordering::SeqCst); // 想顺便统计并发
let r = limiter.write_durable(&path, data).await;
```

而被调用的函数，内部已经有一把 acquire：

```rust
pub async fn write_durable(&self, path: &Path, data: &[u8]) -> io::Result<()> {
    let _permit = self.permits.acquire().await.expect("Semaphore 未关闭");
    tokio_durable_write(path, data).await
}
```

同一个任务，连续两次 `acquire()`，申请的是同一个 `Semaphore` 实例。这就是问题的全部起点。

## 二、四步推演死锁怎么形成

假设 `Semaphore::new(4)`，池子里有 4 张 permit，40 个任务同时提交。

**第一步**，前 4 个任务在外层 `acquire()` 成功，各拿走一张，池子归零。剩下 36 个任务连外层都拿不到，堵在门口。

**第二步**，这 4 个任务往下走，调用 `write_durable`，里面要再 `acquire()` 一张。池子已经空了，于是 `.await` 把这 4 个任务挂起。

**第三步**是关键。任务挂起的时候，外层那个 `_permit` 变量还活着。Rust 的 RAII 要等 async 块结束才会 `drop` 它，而 async 块正卡在第二步的 `.await` 上，永远走不到结束。

**第四步**，闭环成了。外层 permit 要等块结束才归还，块结束要等 `write_durable` 返回，`write_durable` 又要等有新 permit。三者互相等，谁都不动。

一句话概括：`acquire()` 不是登记，是消耗。你持有的那张许可在 `await` 期间没还回池子，却想再从同一个池子拿第二张，等于自己等自己。

## 三、最小反例：一张 permit 也能死

不需要 40 个任务。一个任务、一张 permit，照样死锁：

```rust
let limiter = DiskLimiter::new(1);
let _outer = limiter.permits.acquire().await.unwrap(); // 拿走唯一一张
limiter.write_durable(&path, data).await;             // 内部再申请，永久阻塞
```

这说明问题跟并发数没关系，跟"同一个任务在持有许可时又申请同一把锁"有关。Semaphore 没有可重入语义，它不看调用者是谁，只看池子里还有没有。

要验证这件事又不想真把进程卡死，可以用 `tokio::time::timeout` 包一层。超时到了就说明死锁确实发生，程序正常退出并报告结果：

```rust
let limiter = Arc::new(DiskLimiter::new(1));
let outcome = tokio::time::timeout(
    Duration::from_millis(300),
    async {
        let _outer = limiter.permits.acquire().await.unwrap();
        limiter.write_durable(&path, data).await
    },
).await;

match outcome {
    Err(_) => println!("超时：死锁复现成功"),
    Ok(_) => println!("意外完成"),
}
```

配套示例 `11_semaphore_self_deadlock` 就是这个思路，直接 `cargo run --example 11_semaphore_self_deadlock` 能看到完整输出。

## 四、为什么这一行特别隐蔽

因为从表面看，它只是"加一行统计并发的代码"。原来的 `DiskLimiter` 本来是对的，申请点只有一处，就在 `write_durable` 内部。为了演示"峰值并发"，我在外面又包了一层 acquire，自以为只是拿个计数，实际上把申请层次从一层变成两层，直接改掉了并发语义。

这类问题的通用信号是：**一个 async 函数内部会 acquire，你在调用它之前先持有了同一个资源。** 不限于 tokio。标准库的 `Mutex` 锁两次、一个请求里从连接池借两条连接再互相等，都是同一个模式。排查时只要看到"持牌状态下 await 一个也会拿牌的函数"，就该停下来看一眼。

## 五、正确做法

**只在一个点 acquire。** 库已经把申请点封在 `write_durable` 里，调用方直接 `await` 它，别再自己拿 permit。这是最简单也最稳的做法。

**要观测就在 acquire 之后埋点。** 计数必须放在拿到 permit 之后，测出来的峰值才是真实的并发上限：

```rust
pub async fn write_durable(&self, path: &Path, data: &[u8]) -> io::Result<()> {
    let _permit = self.permits.acquire().await.expect("Semaphore 未关闭");
    let cur = self.active.fetch_add(1, Ordering::SeqCst) + 1;
    self.peak.fetch_max(cur, Ordering::SeqCst);
    let r = tokio_durable_write(path, data).await;
    self.active.fetch_sub(1, Ordering::SeqCst);
    r
}
```

改完之后，40 个任务、4 张 permit，实测峰值正好是 4。之前是永久挂起，现在是正常排队。

**要降级就用 `try_acquire`。** 它满了立刻返回错误，不挂起，所以不会死锁。但那次写入也就不会发生了，适合直接回 503，不适合"先拿着牌再等"。

**别在持牌状态下调用会再 acquire 的函数。** 如果确实需要更细的控制，就把申请点提到外层，然后把内层的那次去掉，两个层次只能留一个。

## 六、落地清单

**Semaphore 的申请点全工程只留一处。** 要么在库里，要么在调用方，两边都写就是埋雷。

**观测指标放在 acquire 之后。** 放在之前会把排队等待的任务也算成并发，数字虚高，还掩盖问题。

**看到持有资源再 await 拿同类资源，直接判定为风险。** 这是自死锁的标准长相。

**复现死锁用 timeout 包一层。** 既能确认问题存在，又不会让测试进程永久卡住。

**降级路径用 try_acquire，别用 acquire。** 前者报错返回，后者无限等待。

回到开头那 40 个卡死的任务。删掉外层那行 acquire，峰值埋点挪进库里，进程从超时 124 变成全部完成。改动只有几行，代价是得先想清楚一张 permit 到底被谁拿着、什么时候还。
