# 数系统调用，确认缓冲是否生效
strace -c -e trace=write,read,openat,fsync,fdatasync ./app

# 看设备层真实压力
iostat -x 1

# 抓目录同步是否发生
strace -e trace=fsync,fdatasync,rename,renameat ./app 2>&1 | grep -E 'fsync|rename'
