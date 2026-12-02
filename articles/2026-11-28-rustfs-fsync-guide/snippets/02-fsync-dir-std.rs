pub(crate) fn fsync_dir_std(dir: impl AsRef<Path>) -> io::Result<()> {
    fsync_directory_handle_std(dir.as_ref(), None)
}

pub(crate) fn fsync_directory_handle_std(dir: &Path, opened: Option<&std::fs::File>) -> io::Result<()> {
    // ...
    match opened {
        Some(file) => file.sync_all()?,                    // fsync，刷目录条目
        None => std::fs::File::open(dir)?.sync_all()?,
    }
}
