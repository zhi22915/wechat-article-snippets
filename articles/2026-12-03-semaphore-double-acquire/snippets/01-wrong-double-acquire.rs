// 错误示范
let _permit = limiter.permits.acquire().await.unwrap();
let cur = inflight.fetch_add(1, Ordering::SeqCst); // 想顺便统计并发
let r = limiter.write_durable(&path, data).await;
