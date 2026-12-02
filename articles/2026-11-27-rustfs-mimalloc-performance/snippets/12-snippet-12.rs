let class = MiMalloc::good_size(1000);     // 该尺寸落到哪个 size class
let usable = MiMalloc::usable_size(ptr);   // 实际可用字节数
