pub fn sync_all(&self) -> io::Result<()> {
    self.inner.fsync()
}

pub fn sync_data(&self) -> io::Result<()> {
    self.inner.datasync()
}
