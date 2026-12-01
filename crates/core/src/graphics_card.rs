//! What Demucs needs to run on an `NVIDIA` card (ADR-018): the build of ONNX Runtime for
//! CUDA and `NVIDIA`'s libraries, from their packages on `PyPI`. They are downloaded like a
//! model and unpacked into a folder; `scripts/fetch-cuda.sh` takes the same packages.

use crate::{CatalogueModel, ModelEntry, ModelFile, ModelTerms};

/// Its name in requests and of its folder.
pub const GRAPHICS_CARD_ID: &str = "cuda";
/// Within that folder: the folder of the unpacked libraries.
pub const GRAPHICS_CARD_LIBRARIES: &str = "libraries";
/// Within that folder: written when all libraries are unpacked.
pub const GRAPHICS_CARD_COMPLETE: &str = "libraries/complete";
/// Tells the analysis program where the libraries lie; empty to leave the card alone, and
/// not set for the folder `cuda` beside the program, if there is one.
pub const GRAPHICS_CARD_VARIABLE: &str = "VELTRUNOX_CUDA_FOLDER";

/// Where the packages lie on `PyPI`.
const SOURCE: &str = "https://files.pythonhosted.org/packages";

/// Path, name, size and checksum of one package.
type Package = (&'static str, &'static str, u64, &'static str);

#[cfg(windows)]
const PACKAGES: [Package; 8] = [
    (
        "0d/eb/a133a6be3066f7ab659a4d4aec6a4a362e53379de91e08bb7b6d697600b1",
        "onnxruntime_gpu-1.32.0-cp311-cp311-win_amd64.whl",
        157_763_810,
        "eb141a4b6f49f76af1d0a7bcbc3ef7d55b63a8bcdb6ed0816765e1c20449a5f5",
    ),
    (
        "35/99/e07dd9565d2e0317c1a62ff39ae9fc0542c048f74bcfc777c8be97710347",
        "nvidia_cuda_runtime-13.5.37-py3-none-win_amd64.whl",
        2_780_254,
        "f225d3fa5ea6bfbb58fc4979ef72375cbe661d9107f0d8a4ff22cc151525e4a9",
    ),
    (
        "12/39/e1b1b4adb8b171894d9a89035df0596d448cf73dc403802d24dbe30cc0be",
        "nvidia_cublas-13.10.0.20-py3-none-win_amd64.whl",
        427_284_863,
        "c310b749eea855b88fafb906de08d6819b87216c6711640771764fea5dcd8546",
    ),
    (
        "94/79/8f2a7125f560b86571c0be3dbf10e33041187bc4a8cf66107541fe8e5cce",
        "nvidia_cufft-12.5.0.14-py3-none-win_amd64.whl",
        164_476_208,
        "78e7585159ecf37d73af1ce43a5dea7fd3360e1af71cde08f070c07966a336bc",
    ),
    (
        "ee/b6/5b38490991b6875ae60c4f41e190ac91cadd1e6a1324b152999cc4a3f580",
        "nvidia_curand-10.4.5.25-py3-none-win_amd64.whl",
        77_330_709,
        "f6a02a70f5b9715235df31a164a4bf3237a45be1600a5f435f5e4a0d8682eb22",
    ),
    (
        "48/9c/26e6bdd31c97c389aa565b49c916be0dec17dd61dad6cd33fee286d1b946",
        "nvidia_cudnn_cu13-9.28.1.4-py3-none-win_amd64.whl",
        407_065_099,
        "73d874c6bd8a1c75ca040228f77c4e163efe9bab3b65bd85914e2b7334ac68ee",
    ),
    (
        "9f/6c/241c5155199a6de55bad8862213ed64b487dc9526aae817e4af31afea1a4",
        "nvidia_cuda_nvrtc-13.5.37-py3-none-win_amd64.whl",
        49_248_991,
        "e8e6c10b251385707ae3abd7b4ee118de6736fd7678d0f0f4eab4d759f679c21",
    ),
    (
        "a7/53/c43398492e8374880d5e01c23c4dac33ba0c3bd03515d6ecc574254c0967",
        "nvidia_nvjitlink-13.5.37-py3-none-win_amd64.whl",
        41_467_665,
        "4465d4e8f2212118220b580c82523c5654f93a62906bd51d29d79bdfc12376c1",
    ),
];

#[cfg(not(windows))]
const PACKAGES: [Package; 8] = [
    (
        "36/c2/0b73c15631ede13dcb3a29767f47793888bb513085dca90e9b4bcda5a846",
        "onnxruntime_gpu-1.32.0-cp311-cp311-manylinux_2_28_x86_64.whl",
        251_392_134,
        "04d62a0c3df806ece84aa0021b5a5fa7f0ec4a677e96703fb6d7b64c49f12580",
    ),
    (
        "0b/7c/14b8f5518f8951e9dca57ea80f44f8ea8bcc8671812e6cc38009f3205e57",
        "nvidia_cuda_runtime-13.5.37-py3-none-manylinux2014_x86_64.manylinux_2_17_x86_64.whl",
        2_504_024,
        "df2b79a8852f10d1fef8c848489c49eebb5754051bf870202a862831412b179d",
    ),
    (
        "b4/12/16628161ed8c109c8c73b38167df50cbc630a8a6e6548e2534d461526c3c",
        "nvidia_cublas-13.10.0.20-py3-none-manylinux1_x86_64.manylinux_2_5_x86_64.whl",
        444_289_903,
        "dcc6d63884c53d07e267ce7e6feac17b2538cebaafec5db865736c3e28e4dc84",
    ),
    (
        "c6/8f/f909edaadf9a7acf1b92f805a384b6984193bd595b45005f8e320d4170cf",
        "nvidia_cufft-12.5.0.14-py3-none-manylinux2014_x86_64.manylinux_2_17_x86_64.whl",
        165_072_555,
        "b8be26837a5abad2b5b74f3e92dd29f622a42934b355be0961a48712cbba23ad",
    ),
    (
        "12/63/636e5dc9afb2959bfc0042a357d5567358df829b66c96d9fc36d77dc0596",
        "nvidia_curand-10.4.5.25-py3-none-manylinux_2_27_x86_64.whl",
        77_113_015,
        "22bb226a857e5888fe6b54ae465fc4371296bcff13a35f79e19691bcf454f529",
    ),
    (
        "ef/6f/94535c450d44a68ef0b43d7a5e54c0e5ecda2ca3db7daec5d54c8d94e0d8",
        "nvidia_cudnn_cu13-9.28.1.4-py3-none-manylinux_2_27_x86_64.whl",
        516_817_937,
        "a54f205b1db1f2895d99f398754db1369816f0569dd459731f925635cf7b65ec",
    ),
    (
        "a9/54/db4e7f650746265f61c05cf1f8f556dd8c6739b58c823fbc9a7d6fda3247",
        "nvidia_cuda_nvrtc-13.5.37-py3-none-manylinux2010_x86_64.manylinux_2_12_x86_64.whl",
        58_185_930,
        "86b4d68058807988b7d9af5b44917a0601e9c337f35ccd657bfb3c759ff8d8bc",
    ),
    (
        "cc/1f/2321702b8d60b4b4dd18b957f61612dbac9cb1c07e940cf6582106b7c8b8",
        "nvidia_nvjitlink-13.5.37-py3-none-manylinux2010_x86_64.manylinux_2_12_x86_64.whl",
        46_642_491,
        "280d7cb9649704145f074b8dbde500de04ce02d0872e066e20a83c17bcaa93eb",
    ),
];

/// The download for this system.
pub(crate) fn libraries() -> ModelEntry {
    ModelEntry {
        model: CatalogueModel::GraphicsCard,
        url: SOURCE.to_owned(),
        files: PACKAGES
            .iter()
            .map(|&(path, name, bytes, sha256)| ModelFile {
                name,
                url: format!("{SOURCE}/{path}/{name}"),
                bytes,
                sha256: sha256.to_owned(),
            })
            .collect(),
        terms: ModelTerms::Nvidia,
    }
}
