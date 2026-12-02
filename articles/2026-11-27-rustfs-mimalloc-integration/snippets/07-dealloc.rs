unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
    let ptr = unsafe { NonNull::new_unchecked(ptr) };
    unsafe { rustfs_mimalloc::MiMalloc::free_csize_nonnull(ptr, layout.size()) };
    rustfs::memory_observability::record_diagnostic_global_allocator_resize(layout.size(), 0);
}
