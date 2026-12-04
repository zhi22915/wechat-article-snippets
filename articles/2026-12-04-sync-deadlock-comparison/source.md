# 两篇死锁一篇正确写法，三篇合一完整对照

前面三篇分开写了双层 acquire 死锁、Barrier 死锁、Barrier 正确写法。三篇合起来其实只讲了一件事，一个任务在等一个条件，这个条件要么得由自己先放手才成立，要么得由别人到达才成立。放手和到达，是两道不同的线。

这篇把三篇收进一篇。先各用最短的篇幅把形态说清，再铺一张总对照表，末了合并落地清单。想回看某一篇的完整推演，可以顺着文末的示例编号找回去。

## 一、三句话概括三种形态

**双层 acquire**。一个任务拿着 permit，去调用一个内部还要 acquire 的函数，同一把 Semaphore 的两张牌被同一个任务一占一等。

**Barrier 死锁**。一组任务拿着 permit 在栅栏前等其他人到齐，而没到的那个人需要 permit 才能到达；或者栅栏建了 4 个位置，只来了 3 个人。

**Barrier 正确写法**。任务在栅栏前不持有任何别人需要的东西，n 由单一变量驱动，leader 只做一次收尾，wait 套一层超时。

三句话里都有等。差别只在等的时候，手里有没有攥着别人要用的资源。攥着，环就容易闭上。

## 二、双层 acquire，自己等自己

先看那两行。调用方在外层拿了一张牌，顺手加个并发计数：

```rust
let _permit = limiter.permits.acquire().await.unwrap();
let cur = inflight.fetch_add(1, Ordering::SeqCst);
let r = limiter.write_durable(&path, data).await;
```

而被调用的函数内部已经有一把 acquire：

```rust
pub async fn write_durable(&self, path: &Path, data: &[u8]) -> io::Result<()> {
    let _permit = self.permits.acquire().await.expect("Semaphore 未关闭");
    tokio_durable_write(path, data).await
}
```

4 张 permit、40 个任务。前 4 个拿到外层的牌，池子归零。它们往下调用 write_durable，里面要第二张，挂起。挂起的时候外层那个 `_permit` 还活着，Rust 的 RAII 要等 async 块结束才 drop，而块正卡在第二张牌上。外层等块结束，块等函数返回，函数等新牌，闭环。

最小反例只要一张牌、一个任务：

```rust
let limiter = DiskLimiter::new(1);
let _outer = limiter.permits.acquire().await.unwrap();
limiter.write_durable(&path, data).await;
```

这说明问题跟并发数无关，跟同一个任务在持牌状态下再申请同一把锁有关。Semaphore 没有可重入语义，它不认调用者是谁，只看池子空不空。

正确做法三条。申请点全工程只留一处，库里有了调用方就别再拿。观测埋点放在 acquire 之后，放之前会把排队的人也算成并发，数字虚高还掩盖问题。降级用 try_acquire，它满了立刻返回不挂起，适合直接回错误。

## 三、Barrier 死锁，等人到齐

栅栏的契约只有一句，`Barrier::new(n)` 要凑够 n 个人。三种死法都从这句话长出来。

第一种，数量对不上。new(4) 却只 spawn 3 个任务：

```rust
let barrier = Arc::new(Barrier::new(4));
for _ in 0..3 {
    let b = Arc::clone(&barrier);
    tokio::spawn(async move { b.wait().await });
}
```

3 个人到达后阻塞，等第 4 个，第 4 个不存在。这种错在重构时最常见，原来 4 个 worker 删掉一个，new(4) 忘了跟着改，或者某个分支提前 return 跳过了 wait。

第二种，持牌等栅栏。3 张 permit、4 个任务：

```rust
let sem = Arc::new(Semaphore::new(3));
let barrier = Arc::new(Barrier::new(4));
for _ in 0..4 {
    let (s, b) = (Arc::clone(&sem), Arc::clone(&barrier));
    tokio::spawn(async move {
        let _permit = s.acquire().await.unwrap();
        b.wait().await;
    });
}
```

3 个拿到牌的在栅栏前等第 4 个，第 4 个卡在 acquire，因为牌全被正在等的人占着。跟双层 acquire 的结构一样，都在等一个必须由自己这边先释放才能成立的条件，参与方从一个变成一组，病根没变。

第三种，代际错位。Barrier 每凑够 n 个人就开一代，放行后重置。任务 A 循环 3 次、B 循环 2 次，前两代正常，第三代只有 A 到达，卡死。这种最难查，日志里每次 wait 都正常，总次数也对，错在分布。排查要按代打序号日志。

## 四、Barrier 正确写法，四条就够

第一条，n 由单一变量同时驱动 new 和 spawn 上界：

```rust
let workers = 4;
let barrier = Arc::new(Barrier::new(workers));
for _ in 0..workers {
    let b = Arc::clone(&barrier);
    tokio::spawn(async move { b.wait().await });
}
```

两个数字同源，改一处另一处跟着动。上一篇那种 new(4) 配 3 个任务的死锁，从源头就被掐掉。

第二条，leader 只做一次性的收尾。wait() 返回的 is_leader() 只有末一个到达者是 true，汇总、打日志、推开关放这里，只跑一次。leader 每代重选，别当成某个 worker 的固定身份。

第三条，多轮按代对齐。wait 放在循环体第一行，别塞进 if。只要每个任务的循环次数一致，代际自然对齐，不用逐个数调用点。最常见的破绽是条件提前 break。

第四条，wait 套一层超时：

```rust
match tokio::time::timeout(Duration::from_millis(300), barrier.wait()).await {
    Ok(result) => println!("放行，leader={}", result.is_leader()),
    Err(_) => println!("栅栏超时，参与方可能没到齐"),
}
```

超时不修复问题，它把死锁变成可观测的错误。配合日志打印当前到达人数，线上出问题能立刻定位是哪一代少了谁。复现死锁的测试也这么包，否则测试进程永久挂起，CI 卡在那里比 bug 本身还难查。

还有一条是选择工具。等所有人干完收结果用 JoinSet，一个任务通知另一个用 Notify，只限制并发数量用 Semaphore。栅栏只管一件事，让一组任务同时越过一道线。拿它顶替别的场景，往往就是参与方对不上的起点。

## 五、总对照表

| 维度 | 双层 acquire | Barrier 死锁 | Barrier 正确写法 |
| --- | --- | --- | --- |
| 最少参与者 | 1 个任务 | 2 个任务 | n 个任务 |
| 等待对象 | 同一把锁的第二张 permit | 尚未到齐的其他任务 | 尚未到齐的其他任务 |
| 等待时持有 | 同一把 Semaphore 的 permit | permit 或锁 | 不持有他人需要的资源 |
| 典型成因 | 持牌时再申请同一资源 | 数量不符、持牌等、错代 | 无，但要防被改错 |
| 自查方法 | 数 acquire 点是否唯一 | 数 wait 次数是否等于 n | 数 wait 次数，看有无持牌 |
| 复现特点 | 写了就稳定死锁 | 调度不确定时可能偶尔通过 | 稳定放行 |
| 兜底手段 | try_acquire 降级 | timeout 包 wait | timeout 包 wait |

表里有两处值得停一下。Barrier 死锁和正确写法，等待对象、自查方法一栏完全一样，差别只在等待时有没有持证。双层 acquire 和 Barrier 死锁的等待对象不同，一个是等资源，一个是等人，但兜底思路一致，给等待设一个上界，让它变成可观测的失败。

## 六、病根只有一条

把三种形态的坏味道并排看。双层 acquire 是一个任务拿着 permit 等同一把锁的第二张。持牌等栅栏是一组任务拿着 permit 等第 4 个人到齐，而第 4 个人需要 permit 才能到。正确写法里，任务在栅栏前手里是空的。

差别就在手里有没有攥着别人要用的资源。攥着，就在等一个必须由自己先放手才能成立的条件，环闭上，死锁。松手，等其他任务各自到达，栅栏放行，各走各路。

记住这条比记住每种形态的代码有用。看到持着资源去 await 一个需要该资源才能满足的条件，不用往下推演，直接判定为死锁。

## 七、合并后的落地清单

**Semaphore 的申请点全工程只留一处。** 要么在库里，要么在调用方，两边都写就是埋雷。观测指标放在 acquire 之后，降级路径用 try_acquire。

**栅栏的 n 由一个变量同时驱动 new 和 spawn 上界。** 别写两个数字，重构时一起改。

**wait 放在循环体第一行。** 别塞进条件分支，避免提前 break 造成错代，每代打序号日志。

**等待之前不持有 permit 或锁。** 先汇合，再拿资源，顺序不能反。这是三种死锁共同的那一刀。

**leader 只做一次性的收尾。** 汇总、打日志、推开关放这里，别当成固定身份。

**所有等待都设上界。** wait 用 timeout 包，acquire 用 try_acquire 兜底，让死锁变成可见的错误，保护测试进程和 CI。

**工具选对。** 等结果用 JoinSet，通知用 Notify，限并发用 Semaphore，栅栏只管同时越过一道线。

## 八、三篇与三个示例的对应

| 原篇 | 示例 | 核心场景 |
| --- | --- | --- |
| 双层 acquire 死锁 | `11_semaphore_self_deadlock` | 1 permit 最小反例、4 任务并发反例、40 任务正确写法 |
| Barrier 死锁 | `12_barrier_deadlock` | 数量不符、持牌等栅栏、代际错位、正确写法、超时防护 |
| Barrier 正确写法 | `13_barrier_concurrent_patterns` | 单一变量 n、leader 收尾、多轮对齐、wait 套超时 |
| 本篇合成 | `14_sync_comparison` | 三种形态跑在一个进程里，直接输出并排对照 |

四个示例都在 `rust-io-examples` 工程里，`cargo run --example <名字>` 直接能跑，全部用超时保护，不会让进程真的挂起。三篇分开读是三个案例，合成一篇看是一张对照表。遇到卡死，先问一句等的时候手里攥着什么，答案往往就在那里。
