# Network graphs

What the analyzer ships without learned weights (ADR-018): per model the network as an ONNX
graph, computed constants such as position tables, a recipe that says how the weights file
of the original source becomes `weights.bin` and, for RoFormer, `model.json` with the stems
and the sizes of the transform. The graphs are made with
`tools/export/` and are not edited by hand.

| Folder | Original weights (`https://dl.fbaipublicfiles.com/demucs/hybrid_transformer/`) | SHA-256 |
|---|---|---|
| `demucs4` | `955717e8-8726e21a.th` | `8726e21a993978c7ba086d3872e7608d7d5bfca646ca4aca459ffda844faa8b4` |
| `demucs6` | `5c90dfd2-34c22ccb.th` | `34c22ccb381c6f9fdbf324f04e1e2fe21aaaf293f5ded163a162697ff9a02ddd` |

The weights are not part of Veltrunox; their author states them to be for scientific
purposes only. Observing their terms is the operator's matter.

## RoFormer

| Folder | Model | Original weights | SHA-256 | Terms the source states |
|---|---|---|---|---|
| `bs4` | BS-RoFormer, four stems | [`model_bs_roformer_ep_17_sdr_9.6568.ckpt`](https://github.com/ZFTurbo/Music-Source-Separation-Training/releases/tag/v1.0.12) | `3e9daecd70aaed5b5a0d1f861cc4d77eaa45afb3fc6301b1cf32c1be0f5868fb` | none |
| `sw6` | BS-RoFormer, six stems | [`BS-Rofo-SW-Fixed.ckpt`](https://huggingface.co/koidn/BS-RoFormer-SW-6stem) | `24e7d35ee9c64415673d3fd33e06a67cac2c103c5df6267ba1576459c775916e` | unknown; a copy of an original that is gone |
| `vocals` | Mel-Band RoFormer, vocals | [`MelBandRoformer.ckpt`](https://huggingface.co/KimberleyJSN/melbandroformer) | `87201f4d31afb5bc79993230fc49446918425574db48c01c405e44f365c7559e` | MIT |

Observing the terms is the operator's matter. The graphs were exported with the network code
of [openmirlab](https://github.com/openmirlab/bs-roformer-infer), under this license:

```text
MIT License

Copyright (c) 2025 OpenMIRLab

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## License of the Demucs network

The network of `demucs4` and `demucs6` is that of Demucs, under this license:

```text
MIT License

Copyright (c) Meta Platforms, Inc. and affiliates.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
