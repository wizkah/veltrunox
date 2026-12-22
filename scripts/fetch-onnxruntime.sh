#!/bin/sh
# Fetches ONNX Runtime from Microsoft's Python package on PyPI, checks it and keeps what the
# analyzer needs: on macOS (Apple silicon) the library in target/onnxruntime/macos/, on
# Windows and Linux (x64) the folder target/onnxruntime/<system>/onnxruntime/. From there the
# builds deliver it.
# Usage: scripts/fetch-onnxruntime.sh [macos|windows|linux]   (default: this system)
# ONNXRUNTIME_ARCHIVES names a folder with packages downloaded before.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
. "$root/scripts/unpack-zip.sh"

system=${1:-}
if [ -z "$system" ]; then
    case "$(uname -s)" in
    Darwin) system=macos ;;
    Linux) system=linux ;;
    MINGW* | MSYS* | CYGWIN*) system=windows ;;
    esac
fi
release=1.32.0
host=https://files.pythonhosted.org/packages
case "$system" in
macos)
    archive=onnxruntime-$release-cp311-cp311-macosx_14_0_arm64.whl
    url=$host/b7/5d/50be370b540a6cb9ea173503f5418e8315dfe5757400ad7720542d348b94/$archive
    sum=366b9e53d07812cc5c92822cecf7563b76a8a0f32ba3bb8dd232a206ac3bcb6c
    ;;
windows)
    archive=onnxruntime-$release-cp311-cp311-win_amd64.whl
    url=$host/07/ff/c797464da311c580ec477077a5c65d7841599a46c35392b5978c0a5ae9a4/$archive
    sum=d7e0c45cc5f456ad7805e6dd256a7662736cda9c2fd17becae194eb3c2f6df72
    ;;
linux)
    archive=onnxruntime-$release-cp311-cp311-manylinux_2_28_x86_64.whl
    url=$host/1d/46/e6f356c9539d2eed44126de3421a81e217da2ad91b22dc11b379cb1e384f/$archive
    sum=5a34fc4dfeb5a7b4a74c95dcba1e773d722abda720b474edf1b0c419dc6d163d
    ;;
*)
    echo "Usage: $0 [macos|windows|linux]" >&2
    exit 1
    ;;
esac

downloads=${ONNXRUNTIME_ARCHIVES:-$root/target/onnxruntime/downloads}
mkdir -p "$downloads"
if [ ! -f "$downloads/$archive" ]; then
    # HTTPS only, also where a redirect leads.
    curl -fL --proto '=https' --proto-redir '=https' -o "$downloads/$archive.part" "$url"
    mv "$downloads/$archive.part" "$downloads/$archive"
fi
if command -v sha256sum >/dev/null; then check="sha256sum"; else check="shasum -a 256"; fi
echo "$sum  $downloads/$archive" | $check -c - >/dev/null || {
    echo "wrong checksum: $downloads/$archive" >&2
    exit 1
}

out=$root/target/onnxruntime/$system
[ "$system" = macos ] || out=$out/onnxruntime
work=$root/target/onnxruntime/unpacked
rm -rf "$out" "$work"
mkdir -p "$out/licenses" "$work"
# A wheel is a ZIP archive.
case "$system" in
macos) set -- "libonnxruntime.$release.dylib:libonnxruntime.dylib" ;;
windows) set -- onnxruntime.dll:onnxruntime.dll \
    onnxruntime_providers_shared.dll:onnxruntime_providers_shared.dll ;;
linux) set -- "libonnxruntime.so.$release:libonnxruntime.so" \
    libonnxruntime_providers_shared.so:libonnxruntime_providers_shared.so ;;
esac
unpack_zip "$downloads/$archive" "$work" onnxruntime/LICENSE onnxruntime/ThirdPartyNotices.txt
for file in "$@"; do
    unpack_zip "$downloads/$archive" "$work" "onnxruntime/capi/${file%:*}"
    cp "$work/onnxruntime/capi/${file%:*}" "$out/${file#*:}"
done
cp "$work/onnxruntime/LICENSE" "$work/onnxruntime/ThirdPartyNotices.txt" "$out/licenses/"
rm -rf "$work"
echo "ONNX Runtime $release for $system: $out"
