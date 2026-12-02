#[cfg(all(feature = "hotpath", feature = "hotpath-alloc", not(target_os = "windows")))]
#[global_allocator]
static GLOBAL: hotpath::CountingAllocator<MiMallocAllocator> =
    hotpath::CountingAllocator::with(MiMallocAllocator);
