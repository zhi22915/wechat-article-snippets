static FSYNC_RUNTIME: LazyLock<Option<tokio::runtime::Runtime>> = LazyLock::new(|| {
    let threads = rustfs_utils::get_env_usize(
        rustfs_config::ENV_FSYNC_BLOCKING_THREADS,
        rustfs_config::DEFAULT_FSYNC_BLOCKING_THREADS,
    );
    if threads <= 1 {
        return None;    // 退化为使用主 runtime
    }
    // ... 线程名 rustfs-fsync，栈 512 KiB
});
