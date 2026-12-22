#!/bin/sh
# Fetches OpenVINO from Intel's release, checks it and keeps the libraries the analyzer
# needs in target/openvino/<system>/openvino/, from where the builds deliver them.
# Usage: scripts/fetch-openvino.sh [windows|linux]   (default: this system; x64 only)
# OPENVINO_ARCHIVES names a folder with archives downloaded before.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
. "$root/scripts/unpack-zip.sh"
case "${1:-$(uname -s)}" in
windows | MINGW* | MSYS*) system=windows ;;
linux | Linux) system=linux ;;
*)
    echo "Usage: $0 [windows|linux]" >&2
    exit 1
    ;;
esac

release=2026.4.1
build=2026.4.1.22982.07f9c262b05
if [ "$system" = windows ]; then
    name=openvino_toolkit_windows_${build}_x86_64
    archive=$name.zip
    sum=501edf3a46210ded7d78a6d7d630f5ee4def80598b8aa0ef358a6cd435264084
else
    name=openvino_toolkit_ubuntu24_${build}_x86_64
    archive=$name.tgz
    sum=772ce52d9b0aa375c77d391fccea71450d889c98b9af197bb8f05167a9dabd87
fi

downloads=${OPENVINO_ARCHIVES:-$root/target/openvino/downloads}
mkdir -p "$downloads"
if [ ! -f "$downloads/$archive" ]; then
    # HTTPS only, also where a redirect leads.
    curl -fL --proto '=https' --proto-redir '=https' -o "$downloads/$archive.part" \
        "https://storage.openvinotoolkit.org/repositories/openvino/packages/$release/$system/$archive"
    mv "$downloads/$archive.part" "$downloads/$archive"
fi
echo "$sum  $downloads/$archive" | sha256sum -c - >/dev/null || {
    echo "wrong checksum: $downloads/$archive" >&2
    exit 1
}

out=$root/target/openvino/$system/openvino
work=$root/target/openvino/$system/unpacked
rm -rf "$out" "$work"
mkdir -p "$out/licenses" "$work"
if [ "$system" = windows ]; then
    unpack_zip "$downloads/$archive" "$work" "$name/runtime/bin/intel64/Release/*" \
        "$name/runtime/3rdparty/tbb/bin/tbb12.dll" "$name/runtime/3rdparty/tbb/bin/tbbmalloc.dll" \
        "$name/runtime/3rdparty/tbb/TBB-LICENSE" "$name/docs/licensing/*"
    libraries=$work/$name/runtime/bin/intel64/Release
    for file in openvino openvino_c openvino_intel_cpu_plugin openvino_onnx_frontend; do
        cp "$libraries/$file.dll" "$out/"
    done
    cp "$work/$name/runtime/3rdparty/tbb/bin/tbb12.dll" \
        "$work/$name/runtime/3rdparty/tbb/bin/tbbmalloc.dll" "$out/"
else
    tar -xzf "$downloads/$archive" -C "$work" "$name/runtime/lib/intel64" \
        "$name/runtime/3rdparty/tbb" "$name/docs/licensing"
    libraries=$work/$name/runtime/lib/intel64
    short=2641
    # The loader of the analyzer asks for the plain name, the libraries for the others.
    cp -L "$libraries/libopenvino_c.so" "$out/libopenvino_c.so"
    cp -L "$libraries/libopenvino_c.so.$short" "$libraries/libopenvino.so.$short" \
        "$libraries/libopenvino_onnx_frontend.so.$short" \
        "$libraries/libopenvino_intel_cpu_plugin.so" "$out/"
    cp -L "$work/$name/runtime/3rdparty/tbb/lib/libtbb.so.12" \
        "$work/$name/runtime/3rdparty/tbb/lib/libtbbmalloc.so.2" "$out/"
fi
licensing=$work/$name/docs/licensing
cp "$licensing/LICENSE" "$licensing/runtime-third-party-programs.txt" \
    "$licensing/onednn_third-party-programs.txt" \
    "$licensing/onetbb_third-party-programs.txt" "$out/licenses/"
cp "$work/$name/runtime/3rdparty/tbb/TBB-LICENSE" "$out/licenses/" 2>/dev/null || true
rm -rf "$work"
echo "OpenVINO $release for $system: $out"
