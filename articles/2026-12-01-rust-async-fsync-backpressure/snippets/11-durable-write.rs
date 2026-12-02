use tokio::fs::File;
use tokio::io::AsyncWriteExt;

async fn durable_write(path: &str, data: &[u8]) -> io::Result<()> {
    let mut f = File::create(path).await?;
    f.write_all(data).await?;
    f.sync_all().await?;   // 内部先 complete_inflight，再刷盘
    Ok(())
}
