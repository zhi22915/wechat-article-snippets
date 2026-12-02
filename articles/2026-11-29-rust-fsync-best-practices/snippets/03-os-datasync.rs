#[cfg(not(any(
    target_os = "android", target_os = "fuchsia", target_os = "freebsd",
    target_os = "linux", target_os = "cygwin", target_os = "netbsd",
    target_os = "openbsd", target_os = "nto", target_os = "hurd",
    target_vendor = "apple",
)))]
unsafe fn os_datasync(fd: c_int) -> c_int {
    libc::fsync(fd)
}
