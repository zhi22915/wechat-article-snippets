let mut w = io::BufWriter::with_capacity(64 * 1024, f);
w.write_all(data)?;
w.flush()?;
let f = w.into_inner().map_err(|e| e.into_error())?;
f.sync_data()?;
