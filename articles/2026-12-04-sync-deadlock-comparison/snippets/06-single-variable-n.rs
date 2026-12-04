let workers = 4;
let barrier = Arc::new(Barrier::new(workers));
for _ in 0..workers {
    let b = Arc::clone(&barrier);
    tokio::spawn(async move { b.wait().await });
}
