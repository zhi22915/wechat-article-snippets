pub async fn write_durable(&self, path: &Path, data: &[u8]) -> io::Result<()> {
    let _permit = self.permits.acquire().await.expect("Semaphore 未关闭");
    let cur = self.active.fetch_add(1, Ordering::SeqCst) + 1;
    self.peak.fetch_max(cur, Ordering::SeqCst);
    let r = tokio_durable_write(path, data).await;
    self.active.fetch_sub(1, Ordering::SeqCst);
    r
}
