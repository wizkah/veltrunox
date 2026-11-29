"""Downloads files and checks them against known sums, for install.py and
download_roformer.py. Uses curl, which Windows, macOS and Linux bring along."""
import hashlib
import subprocess


def checksum(path):
    with open(path, "rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def fetch(url, target, expected):
    """Leaves a file with the expected sum at target; an interrupted download is resumed."""
    if target.is_file() and checksum(target) == expected:
        return
    target.parent.mkdir(parents=True, exist_ok=True)
    partial = target.with_name(target.name + ".part")
    subprocess.run(
        ["curl", "-fL", "--progress-bar", "-C", "-", "-o", str(partial), url], check=True
    )
    if checksum(partial) != expected:
        partial.unlink()
        raise SystemExit(f"wrong checksum: {target}")
    partial.replace(target)
