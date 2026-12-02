static FSYNC_RUNTIME: LazyLock<Option<tokio::runtime::Runtime>> = LazyLock::new(|| {
    let threads = rustfs_utils::get_env_usize(
        rustfs_config::ENV_FSYNC_BLOCKING_THREADS,
        rustfs_config::DEFAULT_FSYNC_BLOCKING_THREADS,
    );
    if threads <= 1 {
        return None;    // 退化为使用主 runtime，行为零变化
    }
    let workers = crate::runtime::detect_worker_parallelism().get().min(8);
    let mut builder = tokio::runtime::Builder::new_multi_thread();
    builder
        .worker_threads(workers)
        .max_blocking_threads(threads)
        .thread_name("rustfs-fsync")
        .thread_stack_size(512 * 1024)
        .enable_all();
    // ...
});
