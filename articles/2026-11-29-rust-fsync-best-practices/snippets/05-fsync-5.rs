pub fn fsync(&self) -> io::Result<()> {
    cvt(unsafe { c::FlushFileBuffers(self.handle.as_raw_handle()) })?;
    Ok(())
}

pub fn datasync(&self) -> io::Result<()> {
    self.fsync()
}
