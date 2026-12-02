let mut writer = BufWriter::new(File::create(path)?);
writer.write_all(contents)?;
writer.flush()?;   // 用户缓冲区交给内核，错误在这里暴露
