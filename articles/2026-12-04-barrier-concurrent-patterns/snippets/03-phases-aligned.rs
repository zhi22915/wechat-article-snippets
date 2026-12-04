for phase in 0..3 {
    barrier.wait().await;   // 三个 worker 都进同一代
    compute_phase(phase).await;
}
