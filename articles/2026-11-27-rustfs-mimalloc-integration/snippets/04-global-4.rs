#[cfg(all(
    not(feature = "diagnostic-allocator-live"),
    not(all(feature = "hotpath", feature = "hotpath-alloc")),
    not(target_os = "windows")
))]
#[global_allocator]
static GLOBAL: rustfs_mimalloc::MiMalloc = rustfs_mimalloc::MiMalloc;
