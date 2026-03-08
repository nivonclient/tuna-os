qemu-system-x86_64 -bios OVMF_X64.fd -drive format=raw,file=fat:rw:D:\image

cargo +nightly build --release
