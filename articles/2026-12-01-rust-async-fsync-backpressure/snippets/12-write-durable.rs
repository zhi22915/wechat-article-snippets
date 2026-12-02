use std::sync::Arc;
use tokio::sync::Semaphore;

struct DiskLimiter {
    permits: Arc<Semaphore>,
}

impl DiskLimiter {
    async fn write_durable(&self, path: &str, data: &[u8]) -> io::Result<()> {
        // 拿不到就在此等待，不占阻塞线程
        let _permit = self.permits.acquire().await.unwrap();
        let mut f = tokio::fs::File::create(path).await?;
        f.write_all(data).await?;
        f.sync_all().await
    }
}
