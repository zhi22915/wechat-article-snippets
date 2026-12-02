pub const DEFAULT_BUF_SIZE: usize =
    if cfg!(target_os = "espidf") { 512 } else { 8 * 1024 };
