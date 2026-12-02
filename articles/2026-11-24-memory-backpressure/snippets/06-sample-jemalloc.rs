/// 每秒采样，让 min/max gauge 抓住两次采集之间的峰值
async fn sample_jemalloc() {
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    loop {
        interval.tick().await;
        // jemalloc 缓存了统计，推进 epoch 才能刷新
        if epoch::advance().is_ok() {
            ALLOCATED.record(stats::allocated::read());
            ACTIVE.record(stats::active::read());
            RESIDENT.record(stats::resident::read());
            RETAINED.record(stats::retained::read());
        }
    }
}
