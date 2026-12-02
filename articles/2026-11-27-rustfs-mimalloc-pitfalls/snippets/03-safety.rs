// SAFETY: The binary entrypoint runs this before RustFS creates any threads.
unsafe {
    rustfs_mimalloc::MiMalloc::option_set_default(
        rustfs_mimalloc_sys::mi_option_t::mi_option_purge_delay,
        0,
    );
}
