let result = barrier.wait().await;
if result.is_leader() {
    let total = counter.load(Ordering::SeqCst);
    println!("本轮全员到齐，累计 {total}");
}
