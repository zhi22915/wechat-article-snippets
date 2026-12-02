// Renaming xl.json to xl.meta should be fully synced to disk.
defer func() {
    if err == nil && s.globalSync {
        globalSync()      // syscall.Sync()
    }
}()
