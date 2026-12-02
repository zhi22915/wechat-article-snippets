// Linux: posix_fallocate，真正分配磁盘块并预留空间
use std::os::unix::io::AsRawFd;

fn preallocate(file: &std::fs::File, size: u64) -> std::io::Result<()> {
    let rc = unsafe {
        libc::posix_fallocate(file.as_raw_fd(), 0, size as libc::off_t)
    };
    if rc != 0 {
        return Err(std::io::Error::from_raw_os_error(rc));
    }
    Ok(())
}
