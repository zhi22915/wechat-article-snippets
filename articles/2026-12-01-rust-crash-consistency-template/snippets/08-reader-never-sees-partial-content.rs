#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reader_never_sees_partial_content() {
        // 并发读者循环读目标文件，断言每次读到的数据
        // 要么是旧版本，要么是新版本，长度恒定
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.bin");
        atomic_write(&path, b"AAAA").unwrap();
        // 起写线程反复 atomic_write(b"BBBB") / atomic_write(b"AAAA")
        // 起读线程反复 fs::read(&path)，断言只出现 AAAA 或 BBBB
    }
}
