pub(crate) fn sync_file(path: &Path) -> io::Result<()> {
    #[cfg(not(windows))]
    let file = std::fs::File::open(path)?;
    file.sync_data()          // 对应 fdatasync，显式调用
}

pub(crate) fn fsync_dir_std(dir: impl AsRef<Path>) -> io::Result<()> {
    fsync_directory_handle_std(dir.as_ref(), None)   // 目录单独刷
}
