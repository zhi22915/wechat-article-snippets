fn write_all(&mut self, mut buf: &[u8]) -> Result<()> {
    while !buf.is_empty() {
        match self.write(buf) {
            Ok(0) => return Err(Error::WRITE_ALL_EOF),  // WriteZero
            Ok(n) => buf = &buf[n..],
            Err(ref e) if e.is_interrupted() => {}       // Interrupted 自动重试
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
