#[cfg(target_vendor = "apple")]
unsafe fn os_fsync(fd: c_int) -> c_int {
    libc::fcntl(fd, libc::F_FULLFSYNC)
}

#[cfg(target_vendor = "apple")]
unsafe fn os_datasync(fd: c_int) -> c_int {
    libc::fcntl(fd, libc::F_FULLFSYNC)
}
