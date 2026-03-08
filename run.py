import subprocess
import sys


def main():
    command = [
        "qemu-system-x86_64",
        "-bios",
        "OVMF_X64.fd",
        "-drive",
        "format=raw,file=fat:rw:D:\\image",
    ]

    result = subprocess.run(command)
    if result.returncode != 0:
        sys.exit(result.returncode)


if __name__ == "__main__":
    main()
