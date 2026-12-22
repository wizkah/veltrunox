#!/bin/sh
# Fetches what Demucs needs to run on an NVIDIA card: ONNX Runtime built for CUDA and
# NVIDIA's libraries, from their packages on PyPI. About 1.3 GB on Windows and 1.6 GB on
# Linux; NVIDIA's libraries are under NVIDIA's own terms (see the licenses that come with
# them). Copy the resulting folder cuda/ beside veltrunox-analyzer.
# Usage: scripts/fetch-cuda.sh [windows|linux] [FOLDER]
#        (default: this system and target/cuda/<system>; x64 only)
# CUDA_ARCHIVES names a folder with packages downloaded before.
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
. "$root/scripts/unpack-zip.sh"

system=${1:-}
if [ -z "$system" ]; then
    case "$(uname -s)" in
    Linux) system=linux ;;
    MINGW* | MSYS* | CYGWIN*) system=windows ;;
    esac
fi
case "$system" in
windows)
    packages='
0d/eb/a133a6be3066f7ab659a4d4aec6a4a362e53379de91e08bb7b6d697600b1 onnxruntime_gpu-1.32.0-cp311-cp311-win_amd64.whl eb141a4b6f49f76af1d0a7bcbc3ef7d55b63a8bcdb6ed0816765e1c20449a5f5
35/99/e07dd9565d2e0317c1a62ff39ae9fc0542c048f74bcfc777c8be97710347 nvidia_cuda_runtime-13.5.37-py3-none-win_amd64.whl f225d3fa5ea6bfbb58fc4979ef72375cbe661d9107f0d8a4ff22cc151525e4a9
12/39/e1b1b4adb8b171894d9a89035df0596d448cf73dc403802d24dbe30cc0be nvidia_cublas-13.10.0.20-py3-none-win_amd64.whl c310b749eea855b88fafb906de08d6819b87216c6711640771764fea5dcd8546
94/79/8f2a7125f560b86571c0be3dbf10e33041187bc4a8cf66107541fe8e5cce nvidia_cufft-12.5.0.14-py3-none-win_amd64.whl 78e7585159ecf37d73af1ce43a5dea7fd3360e1af71cde08f070c07966a336bc
ee/b6/5b38490991b6875ae60c4f41e190ac91cadd1e6a1324b152999cc4a3f580 nvidia_curand-10.4.5.25-py3-none-win_amd64.whl f6a02a70f5b9715235df31a164a4bf3237a45be1600a5f435f5e4a0d8682eb22
48/9c/26e6bdd31c97c389aa565b49c916be0dec17dd61dad6cd33fee286d1b946 nvidia_cudnn_cu13-9.28.1.4-py3-none-win_amd64.whl 73d874c6bd8a1c75ca040228f77c4e163efe9bab3b65bd85914e2b7334ac68ee
9f/6c/241c5155199a6de55bad8862213ed64b487dc9526aae817e4af31afea1a4 nvidia_cuda_nvrtc-13.5.37-py3-none-win_amd64.whl e8e6c10b251385707ae3abd7b4ee118de6736fd7678d0f0f4eab4d759f679c21
a7/53/c43398492e8374880d5e01c23c4dac33ba0c3bd03515d6ecc574254c0967 nvidia_nvjitlink-13.5.37-py3-none-win_amd64.whl 4465d4e8f2212118220b580c82523c5654f93a62906bd51d29d79bdfc12376c1
'
    ;;
linux)
    packages='
36/c2/0b73c15631ede13dcb3a29767f47793888bb513085dca90e9b4bcda5a846 onnxruntime_gpu-1.32.0-cp311-cp311-manylinux_2_28_x86_64.whl 04d62a0c3df806ece84aa0021b5a5fa7f0ec4a677e96703fb6d7b64c49f12580
0b/7c/14b8f5518f8951e9dca57ea80f44f8ea8bcc8671812e6cc38009f3205e57 nvidia_cuda_runtime-13.5.37-py3-none-manylinux2014_x86_64.manylinux_2_17_x86_64.whl df2b79a8852f10d1fef8c848489c49eebb5754051bf870202a862831412b179d
b4/12/16628161ed8c109c8c73b38167df50cbc630a8a6e6548e2534d461526c3c nvidia_cublas-13.10.0.20-py3-none-manylinux1_x86_64.manylinux_2_5_x86_64.whl dcc6d63884c53d07e267ce7e6feac17b2538cebaafec5db865736c3e28e4dc84
c6/8f/f909edaadf9a7acf1b92f805a384b6984193bd595b45005f8e320d4170cf nvidia_cufft-12.5.0.14-py3-none-manylinux2014_x86_64.manylinux_2_17_x86_64.whl b8be26837a5abad2b5b74f3e92dd29f622a42934b355be0961a48712cbba23ad
12/63/636e5dc9afb2959bfc0042a357d5567358df829b66c96d9fc36d77dc0596 nvidia_curand-10.4.5.25-py3-none-manylinux_2_27_x86_64.whl 22bb226a857e5888fe6b54ae465fc4371296bcff13a35f79e19691bcf454f529
ef/6f/94535c450d44a68ef0b43d7a5e54c0e5ecda2ca3db7daec5d54c8d94e0d8 nvidia_cudnn_cu13-9.28.1.4-py3-none-manylinux_2_27_x86_64.whl a54f205b1db1f2895d99f398754db1369816f0569dd459731f925635cf7b65ec
a9/54/db4e7f650746265f61c05cf1f8f556dd8c6739b58c823fbc9a7d6fda3247 nvidia_cuda_nvrtc-13.5.37-py3-none-manylinux2010_x86_64.manylinux_2_12_x86_64.whl 86b4d68058807988b7d9af5b44917a0601e9c337f35ccd657bfb3c759ff8d8bc
cc/1f/2321702b8d60b4b4dd18b957f61612dbac9cb1c07e940cf6582106b7c8b8 nvidia_nvjitlink-13.5.37-py3-none-manylinux2010_x86_64.manylinux_2_12_x86_64.whl 280d7cb9649704145f074b8dbde500de04ce02d0872e066e20a83c17bcaa93eb
'
    ;;
*)
    echo "Usage: $0 [windows|linux] [FOLDER]" >&2
    exit 1
    ;;
esac

downloads=${CUDA_ARCHIVES:-$root/target/cuda/downloads}
out=${2:-$root/target/cuda/$system}/cuda
mkdir -p "$downloads"
if command -v sha256sum >/dev/null; then check="sha256sum"; else check="shasum -a 256"; fi
echo "$packages" | while read -r path archive sum; do
    [ -n "$path" ] || continue
    if [ ! -f "$downloads/$archive" ]; then
        # HTTPS only, also where a redirect leads.
        curl -fL --proto '=https' --proto-redir '=https' -o "$downloads/$archive.part" \
            "https://files.pythonhosted.org/packages/$path/$archive"
        mv "$downloads/$archive.part" "$downloads/$archive"
    fi
    echo "$sum  $downloads/$archive" | $check -c - >/dev/null || {
        echo "wrong checksum: $downloads/$archive" >&2
        exit 1
    }
done

rm -rf "$out"
mkdir -p "$out/licenses"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
echo "$packages" | while read -r path archive sum; do
    [ -n "$path" ] || continue
    name=${archive%%-*}
    # A wheel is a ZIP archive.
    unpack_zip "$downloads/$archive" "$work/$name"
    # The libraries lie side by side, where each finds the others.
    find "$work/$name" -type f \( -name '*.dll' -o -name '*.so' -o -name '*.so.*' \) \
        ! -name '*tensorrt*' ! -name '*pybind*' -exec cp {} "$out/" \;
    find "$work/$name" -type f \( -iname 'license*' -o -iname 'ThirdPartyNotices*' \) |
        while read -r notice; do cp "$notice" "$out/licenses/$name-$(basename "$notice")"; done
    rm -rf "$work/$name"
done
if [ "$system" = linux ]; then
    # The analyzer asks for the plain name.
    cp "$out"/libonnxruntime.so.1.* "$out/libonnxruntime.so"
fi
echo "CUDA for $system: $out"
