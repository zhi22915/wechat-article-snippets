let workers = 4;
let barrier = Arc::new(Barrier::new(workers));
for i in 0..workers {
    let b = Arc::clone(&barrier);
    tokio::spawn(async move {
        b.wait().await;       // 每个 worker 各调一次
        do_work(i).await;
    });
}
