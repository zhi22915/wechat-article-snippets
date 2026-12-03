let barrier = Arc::new(Barrier::new(4));
for i in 0..3 {
    let b = Arc::clone(&barrier);
    tokio::spawn(async move {
        b.wait().await; // 3 个任务都到了，第 4 个永远不会来
    });
}
