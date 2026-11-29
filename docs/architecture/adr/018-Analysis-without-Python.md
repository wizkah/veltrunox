# ADR-018 – Analysis without Python

**Status:** Proposed  
**Date:** 2026-11-29  
**Amends:** ADR-015 (the analysis program and its runtimes), ADR-017 (how the analysis program is built and installed)

## Context

The separation and structure analysis (ADR-015) is a Python program. It needs `uv`, `git` and an environment of about 1.7 GB, and models are installed outside the product. No system shall need a Python environment, and models shall be obtainable from the product.

Trials compared ONNX Runtime, OpenVINO, tract and Burn with PyTorch on Windows (x64, 30 GB) and on a Mac (Apple M3, 8 GB). Correctness matters before speed. The runtimes may differ between systems as long as the results agree.

## Decision

**Program.** The analysis program is written in Rust and keeps the call interface and the package format of ADR-015, so the server's handling of jobs does not change. It is delivered with the application and keeps stopping itself before it exhausts memory or the system disk.

**Runtimes.**

| Network | macOS (Apple Silicon) | Windows |
|---|---|---|
| Demucs | ONNX Runtime, CoreML on the Neural Engine | OpenVINO on the CPU; ONNX Runtime with CUDA as an option for NVIDIA cards |
| RoFormer | ONNX Runtime, CPU | ONNX Runtime, CPU |
| Structure model | ONNX Runtime, CPU | ONNX Runtime, CPU |

The choice for Linux is not made here.

**Models.** The project converts the models to ONNX itself, once, from the original weights; the conversion may use Python. The project hosts no weights. It ships the network graph without weights, and the program downloads the weights from their original source, checks their checksum and puts both together. Sources, sizes, checksums and terms are fixed in a catalogue in the program.

**Obtaining models.** The server lists the models, downloads one with progress and cancellation, and deletes it. Headless servers offer this on the command line and in the web interface, the desktop applications in their interface only. Only installed models are offered for splitting. The terms of a model are shown before it is downloaded; observing them remains the operator's matter.

**Transition.** The program replaces the Python program step by step: Demucs first, then RoFormer, then the structure analysis. Until a part is replaced, it runs with an existing Python installation, and the server chooses the program per job.

## Measurements

180 s of audio unless said otherwise; accuracy is the distance below the PyTorch result, where values under 40 dB count as inaccurate.

| Case | Result |
|---|---|
| Demucs, macOS, CoreML Neural Engine | correct (75 to 120 dB), 63 to 85 s |
| Demucs, macOS, OpenVINO (network rewritten) | about 50 s, but mostly only 28 to 53 dB |
| Demucs, macOS, ONNX Runtime on the CPU | stopped for lack of memory |
| Demucs, Windows, OpenVINO | correct (59 to 95 dB), 23 to 26 s |
| Demucs, Windows, ONNX Runtime on the CPU | correct (83 to 104 dB), 42 to 46 s |
| Demucs, Windows, CUDA (RTX 4080 laptop) | 7 s, 5.5 GB of graphics memory |
| RoFormer, both systems, ONNX Runtime | correct (about 117 to 121 dB) |
| Structure model, both systems, ONNX Runtime | correct (largest difference about 1.5e-06) |

RoFormer and the structure model were tested with random weights. Quality was not judged by ear.

## To be verified before acceptance

- OpenVINO on Windows was measured with Intel's conversion of Demucs, not with the project's own ONNX export. On the Mac OpenVINO reads the own export and gives the same figures as with Intel's file; Windows has to show this. If it does not, this ADR names Intel's file as an exception, or Windows uses ONNX Runtime for Demucs too.
- Windows was measured with artificial audio only.
- RoFormer with its full pieces of 8 s does not fit into 8 GB on the Mac (about 10 GB on Windows). Shorter pieces, a minimum of memory or not offering RoFormer there is to be decided.
- A Mac on which CoreML cannot be used has no way chosen to run Demucs within 8 GB; ONNX Runtime on the CPU does not fit.
- CoreML restricted to the CPU was correct in all runs (75 to 120 dB, 59 to 88 s, 1.3 to 2.5 GB) and needed less memory than the Neural Engine. It is a candidate to replace the Neural Engine in the table above.
- Linux has no runtimes chosen; a trial on x64 (under WSL2) is outstanding.

## Alternatives considered

- ONNX Runtime for everything on both systems: one runtime and the most accurate results, but Demucs on Windows takes nearly twice as long.
- OpenVINO on the Mac: faster, but not accurate enough, and wrong with Intel's unchanged file.
- tract: no further libraries and little memory, but slow on the Windows CPU, does not load the structure model and fails with Metal.
- Burn (through a port of Demucs): inaccurate on the graphics card in several cases, and no RoFormer or structure model.
- DirectML: computes wrongly or does not load the network.
- Keeping the Python program: nothing to port, but the installation stays as it is.

## Consequences

- Windows needs two runtimes in the program and in its delivery.
- Results of the systems agree closely but are not identical bit by bit.
- The spectral transforms, the spectrogram of the structure model and its beat tracking have to be written in Rust.
- CUDA needs about 1.3 GB of further libraries and serves NVIDIA cards only.
- A model can no longer be obtained if its original source disappears.
