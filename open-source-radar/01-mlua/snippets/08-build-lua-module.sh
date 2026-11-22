cargo rustc -- -C link-arg=-undefined -C link-arg=dynamic_lookup
ln -s ./target/debug/libmy_module.dylib ./my_module.so
lua5.4 -e 'require("my_module").hello("world")'
