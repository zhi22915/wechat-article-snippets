pub async fn sync_all(&self) -> io::Result<()> {
    let mut inner = self.inner.lock().await;
    inner.complete_inflight().await;

    let std = self.std.clone();
    asyncify(move || std.sync_all()).await
}
