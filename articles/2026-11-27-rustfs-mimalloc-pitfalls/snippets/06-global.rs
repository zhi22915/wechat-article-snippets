#[cfg(all(feature = "hotpath", feature = "hotpath-alloc", target_os = "windows"))]
#[global_allocator]
static GLOBAL: hotpath::CountingAllocator<std::alloc::System> =
    hotpath::CountingAllocator::with(std::alloc::System);
