import shutil
import subprocess
import sys
from pathlib import Path


def run_command(command, cwd=None):
    result = subprocess.run(command, cwd=cwd)
    if result.returncode != 0:
        sys.exit(result.returncode)


def main():
    project_dir = Path(r"D:\Rust Project\tunaos")
    build_target = (
        project_dir / "target" / "x86_64-unknown-uefi" / "release" / "tunaos.efi"
    )
    destination = Path(r"D:\image\EFI\BOOT\BOOTX64.EFI")

    run_command(["cargo", "+nightly", "build", "--release"], cwd=project_dir)

    if not build_target.exists():
        print("Build output not found:", build_target)
        sys.exit(1)

    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(build_target, destination)

    print("Build and copy completed successfully.")


if __name__ == "__main__":
    main()
