## Downloads

| File | For |
|---|---|
| `Veltrunox-windows-x64-….zip` | Windows 10/11 (x64): unpack the folder and start `Veltrunox.exe` |
| `Veltrunox-macos-arm64-….zip` | macOS 14 or newer on Apple silicon: unpack and move `Veltrunox.app` to Applications |
| `veltrunox-server-linux-x64-….tar.gz` | Linux x64 server with the analysis (glibc 2.39, e.g. Ubuntu 24.04, Debian 13): unpack and run `sudo ./install.sh` |
| `veltrunox-server-linux-arm64-….tar.gz` | 64-bit Raspberry Pi and other Linux ARM64 (Debian 12 or newer), without the analysis: unpack and run `sudo ./install.sh` |

The applications are not signed. On Windows, SmartScreen warns on first start: choose “More info”, then “Run anyway”. On macOS the first start is blocked: open System Settings → Privacy & Security and choose “Open Anyway”, or run `xattr -dr com.apple.quarantine /Applications/Veltrunox.app`.

`SHA256SUMS.txt` lists the checksums of all files.
