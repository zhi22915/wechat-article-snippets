unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
    let new_ptr = unsafe { rustfs_mimalloc::MiMalloc.realloc(ptr, layout, new_size) };
    if !new_ptr.is_null() {
        rustfs::memory_observability::record_diagnostic_global_allocator_resize(
            layout.size(),
            new_size,
        );
    }
    new_ptr
}
