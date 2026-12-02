strace -f -c -p <pid> -e trace=openat,openat2,close,newfstatat,fstat,statx,getdents64,\
mkdir,mkdirat,rmdir,rename,renameat,renameat2,unlink,unlinkat,read,pread64,\
write,pwrite64,fsync,fdatasync

iostat -x 1
