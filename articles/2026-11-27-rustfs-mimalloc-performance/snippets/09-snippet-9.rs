unsafe {
    let ptr = MiMalloc::malloc_csize(size);      // 已知大小
    let zptr = MiMalloc::zalloc_csize(size);     // 已知大小且清零
    let wptr = MiMalloc::wmalloc_small(wsize);   // 以机器字为单位
    let wzptr = MiMalloc::wzalloc_small(wsize);
}
