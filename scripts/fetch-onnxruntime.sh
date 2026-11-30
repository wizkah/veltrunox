#!/bin/sh
# Fetches ONNX Runtime from Microsoft's Python package on PyPI, checks it and keeps the
# library the analyzer needs on macOS (Apple silicon) in target/onnxruntime/macos/, from
# where the build of the application delivers it.
# Usage: scripts/fetch-onnxruntime.sh
# ONNXRUNTIME_ARCHIVES names a folder with packages downloaded before.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)

release=1.32.0
archive=onnxruntime-$release-cp311-cp311-macosx_14_0_arm64.whl
url=https://files.pythonhosted.org/packages/b7/5d/50be370b540a6cb9ea173503f5418e8315dfe5757400ad7720542d348b94/$archive
sum=366b9e53d07812cc5c92822cecf7563b76a8a0f32ba3bb8dd232a206ac3bcb6c

downloads=${ONNXRUNTIME_ARCHIVES:-$root/target/onnxruntime/downloads}
mkdir -p "$downloads"
if [ ! -f "$downloads/$archive" ]; then
    # HTTPS only, also where a redirect leads.
    curl -fL --proto '=https' --proto-redir '=https' -o "$downloads/$archive.part" "$url"
    mv "$downloads/$archive.part" "$downloads/$archive"
fi
echo "$sum  $downloads/$archive" | shasum -a 256 -c - >/dev/null || {
    echo "wrong checksum: $downloads/$archive" >&2
    exit 1
}

out=$root/target/onnxruntime/macos
work=$root/target/onnxruntime/unpacked
rm -rf "$out" "$work"
mkdir -p "$out/licenses" "$work"
# A wheel is a ZIP archive.
unzip -q "$downloads/$archive" "onnxruntime/capi/libonnxruntime.$release.dylib" \
    onnxruntime/LICENSE onnxruntime/ThirdPartyNotices.txt -d "$work"
cp "$work/onnxruntime/capi/libonnxruntime.$release.dylib" "$out/libonnxruntime.dylib"
cp "$work/onnxruntime/LICENSE" "$work/onnxruntime/ThirdPartyNotices.txt" "$out/licenses/"
rm -rf "$work"
echo "ONNX Runtime $release for macOS: $out"
