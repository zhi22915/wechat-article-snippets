unsafe {
    MiMalloc::free_csize_nonnull(ptr, size);
    MiMalloc::free_small(ptr);
    MiMalloc::free_small_nonnull(ptr);
}
