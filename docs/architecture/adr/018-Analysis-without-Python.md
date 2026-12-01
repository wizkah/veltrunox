# ADR-018 – Analysis without Python

**Status:** Accepted  
**Date:** 2026-11-29  
**Amends:** ADR-015 (the analysis program and its runtimes), ADR-017 (how the analysis program is built and installed)

## Context

The separation and structure analysis (ADR-015) is a Python program. It needs `uv`, `git` and an environment of about 1.7 GB, and models are installed outside the product. No system shall need a Python environment, and models shall be obtainable from the product.

Trials compared ONNX Runtime, OpenVINO, tract and Burn with PyTorch on Windows (x64, 30 GB, and Linux under WSL2 on the same machine) and on a Mac (Apple M3, 8 GB). Correctness matters before speed. The runtimes may differ between systems as long as the results agree.

## Decision

**Program.** The analysis program is written in Rust and keeps the call interface and the package format of ADR-015, so the server's handling of jobs does not change. It is delivered with the application and keeps stopping itself before it exhausts memory or the system disk.

**Decoding.** The program decodes with the decoder of the playback, which says what the frames of a recording are, so that the stems lie exactly on what is played; this holds also where ffmpeg would cut frames, such as the priming samples of AAC. The program resamples to 44.1 kHz itself, which counts as correct if its result differs from ffmpeg's resampling of the same frames by at least 60 dB below the signal, with the same length and no offset. ffmpeg is not delivered.

**Runtimes.**

| Network | macOS (Apple Silicon) | Windows and Linux (x64) |
|---|---|---|
| Demucs | ONNX Runtime, CoreML restricted to the CPU | OpenVINO on the CPU; ONNX Runtime with CUDA as an option for NVIDIA cards |
| RoFormer | ONNX Runtime, CPU | ONNX Runtime, CPU |
| Structure model | ONNX Runtime, CPU | ONNX Runtime, CPU |

On Windows and Linux Demucs uses the project's own ONNX export; under OpenVINO it was about as accurate as Intel's file or clearly more accurate. OpenVINO reads the shipped graph with the assembled weights directly, so nothing is converted on the user's machine. On Linux on ARM64 (Raspberry Pi) there is no analysis.

**Delivery of the runtimes.** The runtime libraries come from their official releases and are delivered with the application or installed by its installation script. CUDA and NVIDIA's libraries are an optional download.

**Memory.** RoFormer is not offered on a machine with 8 GB of memory or less, on any system.

**No fallback.** A Mac on which CoreML cannot be used does not separate; the program says so clearly instead of using a less accurate runtime.

**Models.** The project converts the models to ONNX itself, once, from the original weights; the conversion may use Python. The project hosts no weights. It ships the network graph without weights, and the program downloads the weights from their original source, checks their checksum and puts both together. Sources, sizes, checksums and terms are fixed in a catalogue in the program; where the sources of a model state different terms, the stricter ones are named.

**Obtaining models.** The server lists the models, downloads one with progress and cancellation, and deletes it; only administrators download and delete. Headless servers offer this on the command line and in the web interface, the desktop applications in their interface only. Only installed models are offered for splitting. The terms of a model are shown before it is downloaded; observing them remains the operator's matter.

**Transition.** The program replaces the Python program step by step: Demucs first, then RoFormer, then the structure analysis. Until a part is replaced, it runs with an existing Python installation, and the server chooses the program per job.

## Measurements

180 s of audio unless said otherwise; accuracy is the distance below the PyTorch result, where values under 40 dB count as inaccurate.

| Case | Result |
|---|---|
| Demucs, macOS, CoreML restricted to the CPU | correct (75 to 120 dB), 59 to 88 s, 1.3 to 2.5 GB |
| Demucs, macOS, CoreML Neural Engine | correct (75 to 120 dB), 63 to 94 s, 2.7 to 3.1 GB |
| Demucs, macOS, OpenVINO (network rewritten) | about 50 s, but mostly only 28 to 53 dB |
| Demucs, macOS, ONNX Runtime on the CPU | stopped for lack of memory |
| Demucs, Windows, OpenVINO | correct (59 to 103 dB), 22 to 26 s; the project's own export as accurate as ONNX Runtime and about as fast as Intel's file |
| Demucs, Windows, a real recording | OpenVINO with the own export 36 to 39 s, ONNX Runtime on the CPU 58 to 61 s, both at least 62 dB |
| Demucs, Windows, ONNX Runtime on the CPU | correct (83 to 104 dB), 42 to 46 s |
| Demucs, Windows, CUDA (RTX 4080 laptop) | correct (at least 57 dB), 7 s (real recording 9 to 10 s), 5.5 GB of graphics memory |
| Demucs, Linux under WSL2 | as on Windows: OpenVINO with the own export 22 to 26 s, ONNX Runtime on the CPU 35 to 40 s, CUDA 6 to 9 s, all correct |
| RoFormer, all three systems, ONNX Runtime | correct (about 117 to 121 dB) |
| Structure model, all three systems, ONNX Runtime | correct (largest difference about 1.5e-06) |

The rows of RoFormer and the structure model above were measured with random weights. With the published weights on Windows and a real recording:

| Case | Result |
|---|---|
| RoFormer `vocals`, `sw6`, `bs4`, ONNX Runtime, two chunks of 8 s each | correct (stems of audible level at least 116 dB; nearly silent stems of `sw6` at least 76 dB) |
| Structure model, eight folds, ONNX Runtime, 268 s | beats, downbeats and sections the same as with PyTorch; 4.4 GB for one fold |

`mel4`, the overlapping chunks over a whole song and the transforms in Rust were not tested. Quality was not judged by ear.

## Open points

- The memory of the structure model grows with the length of the recording (1.9 GiB in the analysis program at 268 s); longer recordings on machines with 8 GB are untested.
- RoFormer in the analysis program needed up to 6.2 GiB with its full pieces of 8 s; it is offered above 8 GiB; `mel4` needed 5.4 GiB with its pieces of 4 s.
- Linux on x64 was tested under WSL2 only; Linux without a virtual machine is untested.

## Alternatives considered

- ONNX Runtime for everything on both systems: one runtime and the most accurate results, but Demucs on the Windows CPU takes about one and a half times as long or more.
- OpenVINO on the Mac: faster, but not accurate enough, and wrong with Intel's unchanged file.
- tract: no further libraries and little memory, but slow on the Windows CPU, does not load the structure model and fails with Metal.
- Burn (through a port of Demucs): inaccurate on the graphics card in several cases, and no RoFormer or structure model.
- DirectML: computes wrongly or does not load the network.
- Keeping the Python program: nothing to port, but the installation stays as it is.

## Consequences

- Windows and Linux need two runtimes in the program and in its delivery, and OpenVINO's ONNX frontend with it.
- Results of the systems agree closely but are not identical bit by bit.
- The spectral transforms, the spectrogram of the structure model and its beat tracking have to be written in Rust.
- CUDA needs about 1.3 GB of further libraries and serves NVIDIA cards only.
- A model can no longer be obtained if its original source disappears.
