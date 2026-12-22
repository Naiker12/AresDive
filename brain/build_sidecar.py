"""Build a standalone `aresdive-brain` sidecar executable via PyInstaller.

Usage (from repo root):
    pip install pyinstaller
    python brain/build_sidecar.py
"""
from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ENTRY = ROOT / "brain" / "aresdive_brain" / "server.py"
OUT_DIR = ROOT / "apps" / "windows" / "src-tauri" / "binaries"


def main() -> None:
    if shutil.which("pyinstaller") is None:
        raise SystemExit("PyInstaller no está instalado. Ejecuta: pip install pyinstaller")
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    target_triple = "x86_64-pc-windows-msvc" if sys.platform == "win32" else (
        "aarch64-apple-darwin" if sys.platform == "darwin" else "x86_64-unknown-linux-gnu"
    )
    name = f"aresdive-brain-{target_triple}"
    cmd = [
        "pyinstaller",
        "--onefile",
        "--name",
        name,
        "--distpath",
        str(OUT_DIR),
        "--workpath",
        str(ROOT / "build" / "pyinstaller"),
        "--specpath",
        str(ROOT / "build" / "pyinstaller"),
        "--clean",
        str(ENTRY),
    ]
    print("Running:", " ".join(cmd))
    subprocess.run(cmd, cwd=ROOT, check=True)
    print(f"Sidecar ready in {OUT_DIR}")


if __name__ == "__main__":
    main()
