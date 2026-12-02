let result = if let Some(disk_permits) = group.disk_permits.upgrade() {
    run_file_sync_blocking(disk_permits, move || {
        for (files, _resource_unit, result) in &mut batch_files {
            match sync_files(files) {
                Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
                request_result => *result = request_result,
            }
        }
        Ok(batch_files)
    })
    .await
} else {
    Err(io::Error::other("file fdatasync group commit limiter dropped"))
};
