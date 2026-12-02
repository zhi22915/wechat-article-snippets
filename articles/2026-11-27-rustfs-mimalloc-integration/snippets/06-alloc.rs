unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
    let ptr = unsafe { rustfs_mimalloc::MiMalloc.alloc(layout) };
    if !ptr.is_null() {
        rustfs::memory_observability::record_diagnostic_global_allocator_resize(0, layout.size());
    }
    ptr
}
