# ADR-017 – Desktop application on Windows

**Status:** Accepted  
**Date:** 2026-11-28  
**Amended by:** ADR-018 (analysis without Python)  
**Amends:** ADR-014 (desktop application), ADR-015 (how the analysis program is installed and started)

## Context

The desktop application with the server inside (ADR-014) exists for macOS and is wanted for Windows as well, with the analysis into stems (ADR-015).

## Decision

- The Windows application is the same Flutter interface, client core and server as on macOS, for x64. The build is a folder: program, libraries, `data` and the web app in `web`. There is no installer and no signature.
- Data is kept in `%LOCALAPPDATA%\Veltrunox`, the local profile, because a library of recordings is large.
- Only one instance runs per user session; starting again brings its window to the front. A second one would be a second core on the same data and audio device.
- The analysis program is the same Python program. On Windows the server starts the interpreter of its environment with the script, without a wrapper: a batch file would pass the title of a recording, which users choose, through `cmd.exe`. It runs without a console window.
- One installer written in Python serves all systems.
- Analysis runs on the CPU, as on macOS. Graphics cards are not used.
- The interface is drawn with Skia; Impeller, Flutter's default on Windows, is switched off. With several waveforms it took more than five times as long per frame, and while dragging what was shown fell behind the pointer (measurement in `docs/validation/`).

## Alternatives considered

- A batch file as the counterpart of the `run` script: the argument handling of `cmd.exe` is not safe for free text.
- A shell script for installing on each system: model addresses and checksums would be kept twice.
- Analysis on NVIDIA graphics cards: faster for the models run with PyTorch, but a much larger environment, and Demucs, run with OpenVINO, would have to move to PyTorch. Left for later.

## Consequences

- Building needs LLVM (`libclang`) besides Visual Studio's C++ tools, and Windows Developer Mode for Flutter plugins.
- Giving the application to others needs the Visual C++ runtime on their machine, and Windows warns about an unsigned program.
- Key files of the local certificate authority are protected by the permissions of the user's profile only.
- The headless server on Windows builds but is not offered: it has no installer or service.
- Switching Impeller off is a way out that Flutter may remove. The mixer also draws more than it needs to: every position change repaints every waveform. Painting only what moved would help on all platforms and may allow the default renderer again.
