let limiter = DiskLimiter::new(1);
let _outer = limiter.permits.acquire().await.unwrap();
limiter.write_durable(&path, data).await;
