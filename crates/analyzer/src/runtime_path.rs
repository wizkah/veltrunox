//! Where the runtime delivered with the program lies, for the process that loads it.

use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};
use veltrunox_core::GRAPHICS_CARD_VARIABLE;

/// The folder of `OpenVINO`'s libraries beside the program.
const OPENVINO: &str = "openvino";
/// Names the folders the system and the loader of `OpenVINO` search for libraries.
const SEARCH_PATH: &str = if cfg!(windows) {
    "PATH"
} else {
    "LD_LIBRARY_PATH"
};
/// The library of ONNX Runtime is named, not searched for.
const ONNX_RUNTIME: &str = "ORT_DYLIB_PATH";
/// Where it lies beside the program.
const ONNX_RUNTIME_LIBRARY: &str = if cfg!(target_os = "macos") {
    "libonnxruntime.dylib"
} else if cfg!(windows) {
    "onnxruntime/onnxruntime.dll"
} else {
    "onnxruntime/libonnxruntime.so"
};

/// The optional folder with `NVIDIA`'s libraries and the build of ONNX Runtime for them.
const CUDA: &str = "cuda";
const CUDA_ONNX_RUNTIME: &str = if cfg!(windows) {
    "onnxruntime.dll"
} else {
    "libonnxruntime.so"
};
/// Tells the work to try the graphics card.
pub const WITH_CUDA: &str = "VELTRUNOX_CUDA";

/// `delivered` before what is searched already.
fn searched_first(delivered: &[PathBuf], before: Option<OsString>) -> Option<OsString> {
    let before = before.unwrap_or_default();
    let folders = delivered
        .iter()
        .cloned()
        .chain(env::split_paths(&before).filter(|folder| !folder.as_os_str().is_empty()));
    env::join_paths(folders).ok()
}

/// The folder with what the graphics card needs: the one that is named, none for an empty
/// name, else `delivered`.
fn graphics_card_libraries(named: Option<OsString>, delivered: PathBuf) -> PathBuf {
    match named {
        // No file lies in the folder without a name.
        Some(folder) => PathBuf::from(folder),
        None => delivered,
    }
}

/// Lets the process of `command` find what lies beside `program`. Without such a delivery
/// the system finds the runtime as it does otherwise. With `graphics`, and a folder `cuda`
/// beside the program, the process is told to try the graphics card with what lies there.
pub fn add_delivered(command: &mut Command, program: &Path, graphics: bool) {
    let folder = program.parent().unwrap_or_else(|| Path::new(""));
    let beside = |name: &str| -> PathBuf {
        name.split('/')
            .fold(folder.to_owned(), |path, part| path.join(part))
    };
    let named = env::var_os(ONNX_RUNTIME).is_some();
    let library = beside(ONNX_RUNTIME_LIBRARY);
    if library.is_file() && !named {
        command.env(ONNX_RUNTIME, library);
    }
    if cfg!(target_os = "macos") {
        return;
    }
    let mut folders = Vec::new();
    let cuda = graphics_card_libraries(env::var_os(GRAPHICS_CARD_VARIABLE), beside(CUDA));
    if graphics && !cuda.as_os_str().is_empty() && cuda.join(CUDA_ONNX_RUNTIME).is_file() {
        command
            .env(ONNX_RUNTIME, cuda.join(CUDA_ONNX_RUNTIME))
            .env(WITH_CUDA, "1");
        folders.push(cuda);
    }
    let libraries = beside(OPENVINO);
    if libraries.is_dir() {
        folders.push(libraries);
    }
    if !folders.is_empty()
        && let Some(path) = searched_first(&folders, env::var_os(SEARCH_PATH))
    {
        command.env(SEARCH_PATH, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_named_folder_wins_and_an_empty_name_means_none() {
        let delivered = PathBuf::from("beside");
        let named = |name: &str| graphics_card_libraries(Some(name.into()), delivered.clone());
        assert_eq!(graphics_card_libraries(None, delivered.clone()), delivered);
        assert_eq!(named("data"), PathBuf::from("data"));
        assert!(named("").as_os_str().is_empty());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn only_a_delivery_with_libraries_changes_where_they_are_searched() {
        let directory = tempfile::tempdir().unwrap();
        let program = directory.path().join("analyzer");
        let set = |wanted: &str, graphics: bool| {
            let mut command = Command::new(&program);
            add_delivered(&mut command, &program, graphics);
            command
                .get_envs()
                .find(|(name, _)| *name == wanted)
                .and_then(|(_, value)| value.map(OsString::from))
        };
        let searched = || set(SEARCH_PATH, false);
        assert_eq!(searched(), None);
        assert_eq!(set(WITH_CUDA, true), None);

        let libraries = directory.path().join(OPENVINO);
        std::fs::create_dir(&libraries).unwrap();

        let found = searched().unwrap();
        assert_eq!(env::split_paths(&found).next(), Some(libraries.clone()));

        // The graphics card only for work that can use it, and only with its libraries.
        let cuda = directory.path().join(CUDA);
        std::fs::create_dir(&cuda).unwrap();
        std::fs::write(cuda.join(CUDA_ONNX_RUNTIME), b"x").unwrap();
        assert_eq!(set(WITH_CUDA, false), None);
        assert_eq!(set(WITH_CUDA, true), Some("1".into()));
        assert_eq!(
            set(ONNX_RUNTIME, true),
            Some(cuda.join(CUDA_ONNX_RUNTIME).into())
        );
        let found = set(SEARCH_PATH, true).unwrap();
        let first: Vec<_> = env::split_paths(&found).take(2).collect();
        assert_eq!(first, [cuda, libraries]);
    }

    #[test]
    fn the_delivered_libraries_are_searched_first() {
        let before = env::join_paths(["one", "two"]).unwrap();
        let mine = [PathBuf::from("mine")];
        let found = searched_first(&mine, Some(before)).unwrap();
        let folders: Vec<PathBuf> = env::split_paths(&found).collect();
        assert_eq!(folders, ["mine", "one", "two"].map(PathBuf::from));
        assert_eq!(searched_first(&mine, None).unwrap(), "mine");
    }
}
