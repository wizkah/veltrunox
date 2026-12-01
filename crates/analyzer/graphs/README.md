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
| `mel4` | Mel-Band RoFormer, four stems | [`MelBandRoformer4StemFTLarge.ckpt`](https://huggingface.co/SYH99999/MelBandRoformer4StemFTLarge) | `590358e6abe3255d87d7173ca2e4005de082f14cbb466ea4c5ffedbcc3964506` | Apache-2.0 |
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

## Song structure

`structure` is the model of All-In-One, an ensemble of eight folds that share one graph;
`fold0.json` to `fold7.json` are their recipes, `model.json` the threshold the folds were
published with. The weights are
[`harmonix-fold0` to `harmonix-fold7`](https://huggingface.co/taejunkim/allinone), checksums in
the catalogue of the program; their terms are CC BY-NC-SA 4.0 (no commercial use), and
observing them is the operator's matter.

The network and its post-processing are those of
[all-in-one](https://github.com/mir-aidj/all-in-one), exported with
[all-in-one-infer](https://github.com/openmirlab/all-in-one-infer):

```text
MIT License

This package includes code from multiple sources:

1. All-In-One (https://github.com/mir-aidj/all-in-one)
   Copyright (c) 2023 Taejun Kim

2. Integration and Modifications
   Copyright (c) 2025 Bo-Yu Chen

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

The spectrogram and the beat tracking in the program follow
[madmom](https://github.com/CPJKU/madmom), as reimplemented in
[madmom-infer](https://github.com/openmirlab/madmom-infer):

```text
BSD 2-Clause License

Copyright (c) 2012-2014 Department of Computational Perception, Johannes Kepler University, Linz, Austria and Austrian Research Institute for Artificial Intelligence (OFAI), Vienna, Austria (Original madmom)
Copyright (c) 2026 Package Maintainers

This package (madmom-infer) is an independent, from-scratch reimplementation of
algorithms published in madmom by the Department of Computational Perception,
Johannes Kepler University, Linz, Austria, and the Austrian Research Institute
for Artificial Intelligence (OFAI), Vienna, Austria. The original madmom
research, algorithm design, and publications remain the work of the original
authors. madmom-infer provides a from-scratch numpy/scipy (with optional
torch) implementation targeting modern Python, without depending on or
redistributing any of madmom's original source code.

Note: this license covers madmom-infer's SOURCE CODE only. madmom's own
pretrained model weights are separately licensed under CC BY-NC-SA 4.0
(non-commercial) by the original authors, and madmom-infer never bundles or
redistributes them -- see NOTICE.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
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
