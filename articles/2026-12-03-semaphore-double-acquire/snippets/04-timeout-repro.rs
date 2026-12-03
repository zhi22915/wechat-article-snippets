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
