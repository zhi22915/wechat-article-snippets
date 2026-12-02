pub async fn sync_all(&self) -> io::Result<()> {
    // 先等所有在途的写操作完成
    self.complete_inflight().await;
    let inner = self.inner.clone();
    asyncify(move || inner.sync_all()).await
}
