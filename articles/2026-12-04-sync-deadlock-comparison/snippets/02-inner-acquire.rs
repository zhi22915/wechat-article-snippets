pub async fn write_durable(&self, path: &Path, data: &[u8]) -> io::Result<()> {
    let _permit = self.permits.acquire().await.expect("Semaphore 未关闭");
    tokio_durable_write(path, data).await
}
