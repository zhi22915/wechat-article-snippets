let json = MiMalloc::stats_json();      // 结构化 JSON
let text = MiMalloc::stats_print();     // 人类可读文本
let info = MiMalloc::process_info();    // 进程内存信息结构体
let ptext = MiMalloc::process_info_print();
