use std::fs::File;
use std::io::{BufWriter, Write};

fn write_records(path: &str, records: &[&str]) -> std::io::Result<()> {
    let file = File::create(path)?;
    let mut w = BufWriter::with_capacity(64 * 1024, file);

    for r in records {
        writeln!(w, "{r}")?;
    }

    // flush 把缓冲刷进内核页缓存，返回错误
    w.flush()?;

    // into_inner 再刷一次并交还 File，能捕获遗漏的写入错误
    let file = w.into_inner().map_err(|e| e.into_error())?;

    // 到这里只保证数据进了页缓存，落盘还要 sync_all
    file.sync_all()?;
    Ok(())
}
