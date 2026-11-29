#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# ///
"""Downloads RoFormer models into a directory, for install.py.

    uv run --no-project download_roformer.py DIRECTORY [bs4 sw6 mel4 vocals ...]

Without names all of them. Check the terms of each model before using it, see README.md.
"""
import argparse
from pathlib import Path

from fetch import fetch

HERE = Path(__file__).resolve().parent
ZFTURBO = "https://github.com/ZFTurbo/Music-Source-Separation-Training"
ZFTURBO_RAW = "https://raw.githubusercontent.com/ZFTurbo/Music-Source-Separation-Training/main"
HUGGING_FACE = "https://huggingface.co"
BS4 = f"{ZFTURBO}/releases/download/v1.0.12"
SW6 = f"{HUGGING_FACE}/koidn/BS-RoFormer-SW-6stem/resolve/main"
MEL4 = f"{HUGGING_FACE}/SYH99999/MelBandRoformer4StemFTLarge/resolve/main"
VOCALS = f"{HUGGING_FACE}/KimberleyJSN/melbandroformer/resolve/main"
# The model file and the configuration of each model.
MODELS = {
    "bs4": (
        f"{BS4}/model_bs_roformer_ep_17_sdr_9.6568.ckpt",
        f"{BS4}/config_bs_roformer_384_8_2_485100.yaml",
    ),
    "sw6": (f"{SW6}/BS-Rofo-SW-Fixed.ckpt", f"{SW6}/BS-Rofo-SW-Fixed.yaml"),
    "mel4": (f"{MEL4}/MelBandRoformer4StemFTLarge.ckpt", f"{MEL4}/config.yaml"),
    "vocals": (
        f"{VOCALS}/MelBandRoformer.ckpt",
        f"{ZFTURBO_RAW}/configs/KimberleyJensen/config_vocals_mel_band_roformer_kj.yaml",
    ),
}
FILES = ("model.ckpt", "config.yaml")


def known_sums():
    lines = (HERE / "roformer.sha256").read_text(encoding="utf-8").splitlines()
    return {name: expected for expected, name in (line.split() for line in lines if line.strip())}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("directory", type=Path)
    parser.add_argument("models", nargs="*", metavar="MODEL")
    options = parser.parse_args()
    unknown = [name for name in options.models if name not in MODELS]
    if unknown:
        parser.error(f"unknown models: {', '.join(unknown)}")
    sums = known_sums()
    for model in options.models or MODELS:
        for file, url in zip(FILES, MODELS[model]):
            fetch(url, options.directory / model / file, sums[f"{model}/{file}"])


if __name__ == "__main__":
    main()
