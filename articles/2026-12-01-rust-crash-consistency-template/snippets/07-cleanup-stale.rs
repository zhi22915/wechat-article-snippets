fn cleanup_stale(parent: &Path, max_age: std::time::Duration) -> io::Result<()> {
    let now = SystemTime::now();
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') || !name.ends_with(".tmp") {
            continue;
        }
        let age = entry.metadata()?.modified()
            .and_then(|t| now.duration_since(t).map_err(|_| io::Error::OTHER))
            .unwrap_or(std::time::Duration::ZERO);
        if age > max_age {
            let _ = fs::remove_file(entry.path());
        }
    }
    Ok(())
}
