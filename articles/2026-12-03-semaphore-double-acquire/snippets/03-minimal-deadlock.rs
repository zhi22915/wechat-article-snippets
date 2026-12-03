let limiter = DiskLimiter::new(1);
let _outer = limiter.permits.acquire().await.unwrap(); // 拿走唯一一张
limiter.write_durable(&path, data).await;             // 内部再申请，永久阻塞
