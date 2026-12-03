#!/bin/sh
# Builds the web app and a release server with the web app baked in.
# Usage: scripts/build-release.sh [host|pi]   (default: host)
# SKIP_WEB_BUILD=1 takes the web app already built in app/build/web.
# Output: dist/veltrunox-server-<target>/ with the binary, veltrunox.toml and, on Linux,
# install.sh. On Linux x64 also the analysis program with the network graphs, OpenVINO and
# ONNX Runtime (ADR-018); there is no analysis on the Pi, and a server package for macOS has none
# yet (the macOS application has it).
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
target=${1:-host}
cd "$root"
if [ "${SKIP_WEB_BUILD:-}" != 1 ]; then "$root/scripts/build-web.sh"; fi
case "$target" in
host)
    cargo build --release --locked -p veltrunox-server --features embedded-web
    binary="$root/target/release/veltrunox-server"
    ;;
pi)
    "$root/scripts/build-pi.sh" --features embedded-web
    binary="$root/target/aarch64-unknown-linux-gnu/release/veltrunox-server"
    ;;
*)
    echo "Usage: $0 [host|pi]" >&2
    exit 1
    ;;
esac
out="$root/dist/veltrunox-server-$target"
rm -rf "$out"
mkdir -p "$out"
cp "$binary" "$root/dist/veltrunox.toml" "$out/"
if [ "$target" = host ] && [ "$(uname -s)-$(uname -m)" = Linux-x86_64 ]; then
    "$root/scripts/fetch-openvino.sh" linux
    "$root/scripts/fetch-onnxruntime.sh" linux
    cargo build --release --locked -p veltrunox-analyzer
    cp "$root/target/release/veltrunox-analyzer" "$out/"
    cp -R "$root/crates/analyzer/graphs" "$root/target/openvino/linux/openvino" \
        "$root/target/onnxruntime/linux/onnxruntime" "$out/"
fi
if [ "$target" = pi ] || [ "$(uname -s)" = Linux ]; then cp "$root/dist/install.sh" "$out/"; fi
echo "Release: $out"
