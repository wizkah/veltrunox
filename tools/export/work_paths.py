"""The export scripts read and write below the working directory only."""
import os
from pathlib import Path


def in_working_directory(argument):
    """The path an argument names; ends the script if it leads out of the working directory."""
    base = os.path.realpath(os.getcwd())
    path = os.path.realpath(os.path.join(base, argument))
    if not path.startswith(os.path.join(base, "")):
        raise SystemExit(f"not below the working directory: {argument}")
    return Path(path)
