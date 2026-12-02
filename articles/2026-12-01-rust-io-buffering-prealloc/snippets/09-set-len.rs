pub fn set_len(&self, size: u64) -> io::Result<()> {
    self.inner.truncate(size)
}
