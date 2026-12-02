pub fn fsync(&self) -> io::Result<()> {
    cvt_r(|| unsafe { os_fsync(self.as_raw_fd()) })?;
    Ok(())
}

#[cfg(not(target_vendor = "apple"))]
unsafe fn os_fsync(fd: c_int) -> c_int {
    libc::fsync(fd)
}

pub fn datasync(&self) -> io::Result<()> {
    cvt_r(|| unsafe { os_datasync(self.as_raw_fd()) })?;
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "android", /* ... */))]
unsafe fn os_datasync(fd: c_int) -> c_int {
    libc::fdatasync(fd)
}
