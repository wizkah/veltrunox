#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Installs the analysis program into a Veltrunox data directory, where the server finds it.
Needs uv and git.

    uv run --no-project install.py DATA_DIR [ROFORMER_DIR]

ROFORMER_DIR holds the models download_roformer.py fetched; it is linked, not copied.
The data directory of the desktop application is
"~/Library/Application Support/Veltrunox" on macOS and "%LOCALAPPDATA%\\Veltrunox" on Windows.
"""
import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

from fetch import fetch

HERE = Path(__file__).resolve().parent
# analyze.py comes last: on Windows the server takes it for a complete installation.
SCRIPTS = ("guard.py", "openvino_demucs.py", "roformer.py", "analyze.py")
# Intel's conversion of Demucs v4, at a fixed revision and checked against known sums.
DEMUCS = (
    "https://huggingface.co/Intel/demucs-openvino/resolve/"
    "efb3d2bc54f93899b13b72b12c57001e19f09ae2"
)
DEMUCS_FILES = {
    "htdemucs_v4/htdemucs_fwd.bin": "74c4e1ebd68b648ea5a2aabefb65d5c3ba805658037fc97a37b84ce9c72f4eb1",
    "htdemucs_v4/htdemucs_fwd.xml": "1557f96f11cf1667beca60679926bf43b393d3ff71eb4b9a625c6a07bc23f4a4",
    "htdemucs_v4_6s/htdemucs_fwd.bin": "5d66281099b5fdaba8844e306f3d6710b3e0b005fa9aad4514ce7604e24fbec9",
    "htdemucs_v4_6s/htdemucs_fwd.xml": "06c68a8a21a6cefb905575cbe689cfa3241416a4c263271804ae5690f8ba5cbf",
}
# What the server starts on macOS and Linux; on Windows it starts Python itself.
RUN = """#!/bin/sh
here="$(cd "$(dirname "$0")" && pwd -P)"
exec "$here/venv/bin/python" "$here/analyze.py" "$@"
"""
WINDOWS = sys.platform == "win32"


def create_environment(target):
    uv = os.environ.get("UV") or shutil.which("uv")
    if not uv:
        raise SystemExit("uv is not installed, see https://docs.astral.sh/uv/")
    temporary = target / "tmp"
    temporary.mkdir(parents=True, exist_ok=True)
    environment = {**os.environ, "TMPDIR": str(temporary), "TEMP": str(temporary), "TMP": str(temporary)}
    # Python, downloads and temporary files stay with the installation, on its disk.
    environment.setdefault("UV_CACHE_DIR", str(target / "cache" / "uv"))
    environment.setdefault("UV_PYTHON_INSTALL_DIR", str(target / "python"))
    venv = target / "venv"
    python = venv / ("Scripts/python.exe" if WINDOWS else "bin/python")
    for command in (
        [uv, "venv", "--allow-existing", "--python", "3.11", str(venv)],
        [uv, "pip", "install", "--python", str(python), "-r", str(HERE / "requirements.txt")],
    ):
        subprocess.run(command, env=environment, check=True)


def link_directory(source, link):
    """Makes link stand for the directory source; replaces an earlier link, nothing else."""
    if WINDOWS:
        # A junction needs no special rights, unlike a symbolic link.
        import _winapi

        if os.path.lexists(link):
            # Removes a junction without what it points to; fails for a directory with files.
            os.rmdir(link)
        _winapi.CreateJunction(str(source), str(link))
    else:
        if link.is_symlink():
            link.unlink()
        link.symlink_to(source, target_is_directory=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("data_directory", type=Path)
    parser.add_argument("roformer_directory", type=Path, nargs="?")
    options = parser.parse_args()
    target = options.data_directory.resolve() / "analysis"
    roformer = options.roformer_directory
    if roformer and not roformer.is_dir():
        parser.error(f"no such directory: {roformer}")

    create_environment(target)
    if roformer:
        link_directory(roformer.resolve(), target / "roformer")
    for file, expected in DEMUCS_FILES.items():
        fetch(f"{DEMUCS}/{file}", target / "models" / file, expected)
    for script in SCRIPTS:
        shutil.copyfile(HERE / script, target / script)
    installed = target / "analyze.py"
    if not WINDOWS:
        installed = target / "run"
        installed.write_text(RUN, newline="\n")
        installed.chmod(0o755)
    print(f"installed: {installed} (restart the server)")


if __name__ == "__main__":
    main()
