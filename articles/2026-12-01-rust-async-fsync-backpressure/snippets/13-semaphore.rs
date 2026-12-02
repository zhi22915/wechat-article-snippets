match limiter.permits.clone().try_acquire_owned() {
    Ok(permit) => { /* 正常写 */ }
    Err(_) => return Err(io::Error::new(
        io::ErrorKind::WouldBlock, "disk saturated")),
}
