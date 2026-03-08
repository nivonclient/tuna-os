@echo off
set RUSTFLAGS=-Zjson-target-spec
cargo +nightly build --release -Zbuild-std=core,alloc -Zbuild-std-features=compiler-builtins-mem -Zjson-target-spec --target x86_64-tunaos.json
