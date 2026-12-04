let barrier = Arc::new(Barrier::new(4));
for _ in 0..3 {
    let b = Arc::clone(&barrier);
    tokio::spawn(async move { b.wait().await });
}
