let sem = Arc::new(Semaphore::new(3));
let barrier = Arc::new(Barrier::new(4));
for _ in 0..4 {
    let (s, b) = (Arc::clone(&sem), Arc::clone(&barrier));
    tokio::spawn(async move {
        let _permit = s.acquire().await.unwrap();
        b.wait().await;
    });
}
