#[cfg(all(
    feature = "diagnostic-allocator-live",
    not(target_os = "windows"),
    not(all(feature = "hotpath", feature = "hotpath-alloc"))
))]
#[global_allocator]
static GLOBAL: MiMallocAllocator = MiMallocAllocator;
