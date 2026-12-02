// Linux（支持 O_NOATIME 的平台）
// Write with data sync only used only for `xl.meta` writes
writeMode = 0x1000 | syscall.O_NONBLOCK // O_DSYNC

// Windows
writeMode = os.O_SYNC
