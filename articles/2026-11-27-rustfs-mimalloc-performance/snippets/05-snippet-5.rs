let v = MiMalloc::option_get(mi_option_t::mi_option_purge_delay);
let size = MiMalloc::option_get_size(mi_option_t::mi_option_arena_purge_immediate_size);
let enabled = MiMalloc::option_is_enabled(mi_option_t::mi_option_show_stats);
let all = MiMalloc::options_print();
