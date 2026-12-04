# fsync 系列收官，一份能贴在工位上的 Rust 持久化清单

从内存背压写到对象存储对照，这个系列前后铺了七篇。每篇都往源码里挖了一层，结论散在各处，真到线上排障时反而不好找。

这一篇做收拢。把前面验证过的结论压成几张表、一份清单、一棵决策树，按「我现在要写数据，该做什么」的顺序重排。前面讲过原理的地方只留结论，需要细节可以回翻对应篇目。

## 一、先记住三层，所有 bug 都在这三层里

数据从 `write_all` 到磁盘，中间隔着三道关卡。搞混哪一层，是绝大多数持久化故障的根因。

| 层 | 位置 | 谁负责推进 | 成功代表什么 |
| --- | --- | --- | --- |
| L1 用户态缓冲 | `BufWriter` / `BufReader` | `flush` | 数据进内核 |
| L2 页缓存 | 内核 | `sync_data` / `sync_all` | 数据到设备（或设备缓存） |
| L3 目录项 | 文件系统元数据 | `sync_all` 父目录 | 文件名持久 |
| L4 设备缓存 | 磁盘控制器 | `F_FULLFSYNC` 或硬件保障 | 真正掉电不丢 |

四条最常见的错，逐一对应：

```text
只 write_all 不 flush          数据卡在 L1，BufWriter::Drop 还会吞错
只 flush 不 sync_data          数据卡在 L2，断电即丢
sync 了文件没 sync 目录        内容在，名字可能回滚
以为 sync_data 刷了设备缓存    macOS 才是 F_FULLFSYNC，Linux 不是
```

`fsync` 与 `fdatasync` 的差别只在 L2 内部。`fdatasync` 刷数据加必要的尺寸元数据，可以跳过 mtime、atime 这类非关键元数据，所以在 Linux 上更省。这个优化是有平台条件的，下一节的表要背下来。

## 二、三平台语义速查

标准库那层薄封装底下，各平台实现完全不同。这张表来自 `rust-lang/rust` 1.90.0 的 `sys/fs/unix.rs` 与 `sys/fs/windows.rs`。

| 平台 | `sync_all` | `sync_data` | 实战结论 |
| --- | --- | --- | --- |
| Linux / Android | `fsync` | `fdatasync` | 唯一真正分离，`sync_data` 能省元数据写入 |
| macOS / iOS | `F_FULLFSYNC` | `F_FULLFSYNC` | 两者等价且更重，会刷磁盘控制器缓存 |
| Windows | `FlushFileBuffers` | 转调 `fsync` | 完全等价，`sync_data` 无优化 |
| 其他 Unix | `fsync` | `fsync` | `sync_data` 退化为全刷 |

一个反直觉的点：macOS 上 `sync_data` 比 Linux 更慢。写跨平台库时别默认 `sync_data` 一定更轻，性能敏感的分支要按 `cfg` 分开。

`File` 与 `BufWriter` 的 `Drop` 都会忽略关闭和刷新错误，这一条在所有平台上一致。收尾必须显式调用并接住 `Result`。

## 三、对象存储持久化档位速查

两篇源码剖析给出的结论，压成一张选型表。

| 维度 | MinIO 默认 | RustFS strict | RustFS file-sync | RustFS relaxed |
| --- | --- | --- | --- | --- |
| 文件数据 | O_DSYNC 打开即刷 | 提交点 fdatasync | 提交点 fdatasync | 提交点 fdatasync |
| 目录项 | 默认不刷 | `sync_all` 必刷 | 省略 | 省略 |
| 单盘已确认写入 | 靠纠删码兜底 | 完整保证 | 部分保证 | 不保证 |
| 系统关键元数据 | 受保护 | 锁定 strict | 锁定 strict | 锁定 strict |
| 旋钮 | `MINIO_FS_OSYNC`（默认关） | 五档加每桶覆盖 | 同左 | 同左 |
| 适用 | 多节点通用 | 单节点、电源域不独立 | 与 MinIO 行为对齐 | 多节点且电源域独立 |

迁移时有一条硬建议：从 MinIO 迁到 RustFS 先用 `file-sync`，行为差异最小，验证充分后再决定升到 strict 还是降到 relaxed。`relaxed` 的部署前提是「所有节点不会同时断电」，单节点用它会丢对象，官方文档把这条写得很明白。

## 四、按场景检查清单

不用从头推原理，照着场景勾。

### 场景 A，写一个普通文件

```text
[ ] 大量小写入包了 BufWriter，容量按记录尺寸选过
[ ] 收尾 flush 加 into_inner，接住了 Result
[ ] 需要持久化时补 sync_data 或 sync_all
[ ] 用 write_all，没拿 write 的返回值当完整写入
[ ] 缩小文件后显式 seek 到起点
[ ] 缩小或预分配用了正确的手段，set_len 只改长度
```

`set_len` 底层是 `ftruncate`，扩展出来的是稀疏空洞，一个磁盘块都不分配。真要预留空间得走 `posix_fallocate` 一类平台接口，标准库到 1.90 没有稳定的 allocate API。

### 场景 B，原子替换配置或元数据

```text
[ ] 临时文件与目标在同一目录，避免 CrossesDevices
[ ] create_new(true) 加唯一名字，没有固定 .tmp
[ ] 顺序为写数据、sync_data、rename、sync_all 目录
[ ] 四步全部显式调用，不依赖 Drop
[ ] 按 ErrorKind 分类，只对 Interrupted / WouldBlock / AlreadyExists 重试
[ ] 启动时清理陈旧临时文件，带年龄阈值
[ ] 并发读写测过中间态不变量
```

第 4 步「sync_all 目录」最常漏。Unix 上可以 `File::open(dir)?.sync_all()`，Windows 上这条路不通，需要平台接口或接受较弱的目录项保证。

### 场景 C，异步服务落盘

```text
[ ] max_blocking_threads 按磁盘能力调过，没留默认 512
[ ] 用 tokio::fs::File 的 sync_all，它内部先 complete_inflight
[ ] 进阻塞池的路径都有 Semaphore 限流
[ ] 请求尺寸差异大时加了字节预算
[ ] 常驻 worker 用 thread::spawn，长期任务不占池子
[ ] 优雅关闭显式设了 shutdown_timeout
[ ] 监控接了排队数、Semaphore 等待时长、sync 耗时
```

`spawn_blocking` 无法 abort，运行时默认会一直等已启动的任务跑完。`shutdown_timeout` 只是不再等待，任务本身继续运行，发版卡住通常就是这里。

### 场景 D，选型与迁移

```text
[ ] 单节点留在 strict 档，或明确接受纠删码兜底
[ ] relaxed 只在多节点且电源域独立时开
[ ] 系统关键命名空间保持锁定 strict
[ ] 从 MinIO 迁入先用 file-sync 对齐边界
[ ] 组提交当实验特性，开启前有目标硬件压测数据
```

## 五、配置与验证速查

环境变量与常用命令集中在这里。

| 项 | 值 | 说明 |
| --- | --- | --- |
| `MINIO_FS_OSYNC` | 默认 off | 开启后关键 rename 触发全局 `syscall.Sync()`，比目录 fsync 更重 |
| `RUSTFS_*` durability 档 | strict / file-sync / relaxed / none / legacy-off | 可按桶覆盖，`.rustfs.sys` 恒为 strict |
| `ENV_FSYNC_BLOCKING_THREADS` | 默认 64 | RustFS 专用 fsync runtime，设到 1 以下退化为主 runtime |
| tokio `max_blocking_threads` | 默认 512 | 建议按磁盘队列深度设，NVMe 64 到 128 |
| tokio 阻塞线程 `KEEP_ALIVE` | 10 秒 | 一般不改 |

```bash
# 数系统调用，确认缓冲是否生效
strace -c -e trace=write,read,openat,fsync,fdatasync ./app

# 看设备层真实压力
iostat -x 1

# 抓目录同步是否发生
strace -e trace=fsync,fdatasync,rename,renameat ./app 2>&1 | grep -E 'fsync|rename'
```

验证时记住一条，应用层同步次数和设备 IOPS 是两个层级。文件系统 journal、页缓存命中、请求合并都会改变实际物理操作，只盯一个指标容易误判。

## 六、排障决策树

按现象往下走，别一上来就翻代码。

```text
文件是 0 字节或内容缺尾
  ├─ 用了 BufWriter 且靠 Drop 收尾？ → 改 flush 加 into_inner
  ├─ 原地 File::create 截断？       → 改原子写四步
  └─ 磁盘满或配额超限？             → 查 StorageFull / QuotaExceeded，Drop 会吞掉

内容在但文件名消失或退回旧版本
  ├─ rename 后没 sync 目录？        → 补父目录 sync_all
  └─ 临时文件放到别的挂载点？       → 查 CrossesDevices，改同目录

数据写进去了，断电后仍丢
  ├─ 只 flush 没 sync？             → 补 sync_data
  ├─ Linux 上依赖设备缓存？         → 确认硬件有掉电保护或改 sync_all
  └─ 用了 relaxed 档且单节点？     → 回 strict

异步接口 P99 突然飙升，磁盘不忙
  ├─ 阻塞池排队？                   → 看在队任务数，加 Semaphore
  ├─ 每次请求都 sync_all？          → 攒批或组提交
  └─ 自己包了 spawn_blocking？      → 换回 tokio::fs 的 sync_all

迁移后掉电行为与预期不符
  ├─ 从 MinIO 来，用了 strict？     → 先用 file-sync 对齐
  └─ 从 RustFS strict 去 MinIO？    → 目录项保证收窄，验证 heal 流程
```

## 七、这个系列的脉络

七篇按从底层到系统的顺序排下来，回头查的时候按这个索引找。

| 篇 | 主题 | 解决什么 |
| --- | --- | --- |
| 1 | 内存背压 | 三种限界方案，jemalloc 前缀符号与 THP 两个陷阱 |
| 2 | rustfs-mimalloc 三篇系列 | 源码集成、迁移踩坑、性能工具箱 |
| 3 | Rust 1.100.1 解读 | unstable 改动为何影响 stable 类型推断 |
| 4 | RustFS fsync 五档 | 提交点不变量、专用线程池、组提交 |
| 5 | Rust 语言层 fsync | 三平台语义差异、目录同步、tokio 陷阱 |
| 6 | MinIO 与 RustFS 对照 | 固定边界与可插拔分档两种哲学 |
| 7 | 本系列三篇加本篇 | 缓冲预分配、异步背压、崩溃一致性模板、收官清单 |

一条贯穿始终的线：write 的成功、flush 的成功、sync 的成功、目录项的成功，是四件独立的事。类型系统不会替你区分它们，标准库的 `Drop` 还会把最后一截错误悄悄抹掉。能把这四层分开记账，这个系列讲的大部分坑就都能在写代码时避开。
