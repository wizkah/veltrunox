//! Where the runtime delivered with the program lies, for the process that loads it.

use std::{
    env,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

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

/// `delivered` before what is searched already.
fn searched_first(delivered: &Path, before: Option<OsString>) -> Option<OsString> {
    let before = before.unwrap_or_default();
    let folders = std::iter::once(delivered.to_owned())
        .chain(env::split_paths(&before).filter(|folder| !folder.as_os_str().is_empty()));
    env::join_paths(folders).ok()
}

/// Lets the process of `command` find what lies beside `program`. Without such a delivery
/// the system finds the runtime as it does otherwise.
pub fn add_delivered(command: &mut Command, program: &Path) {
    let folder = program.parent().unwrap_or_else(|| Path::new(""));
    let beside = |name: &str| -> PathBuf {
        name.split('/')
            .fold(folder.to_owned(), |path, part| path.join(part))
    };
    let library = beside(ONNX_RUNTIME_LIBRARY);
    if library.is_file() && env::var_os(ONNX_RUNTIME).is_none() {
        command.env(ONNX_RUNTIME, library);
    }
    if cfg!(target_os = "macos") {
        return;
    }
    let libraries = beside(OPENVINO);
    if libraries.is_dir()
        && let Some(path) = searched_first(&libraries, env::var_os(SEARCH_PATH))
    {
        command.env(SEARCH_PATH, path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn only_a_delivery_with_libraries_changes_where_they_are_searched() {
        let directory = tempfile::tempdir().unwrap();
        let program = directory.path().join("analyzer");
        let searched = || {
            let mut command = Command::new(&program);
            add_delivered(&mut command, &program);
            command
                .get_envs()
                .find(|(name, _)| *name == SEARCH_PATH)
                .and_then(|(_, value)| value.map(OsString::from))
        };
        assert_eq!(searched(), None);

        let libraries = directory.path().join(OPENVINO);
        std::fs::create_dir(&libraries).unwrap();

        let found = searched().unwrap();
        assert_eq!(env::split_paths(&found).next(), Some(libraries));
    }

    #[test]
    fn the_delivered_libraries_are_searched_first() {
        let before = env::join_paths(["one", "two"]).unwrap();
        let found = searched_first(Path::new("mine"), Some(before)).unwrap();
        let folders: Vec<PathBuf> = env::split_paths(&found).collect();
        assert_eq!(folders, ["mine", "one", "two"].map(PathBuf::from));
        assert_eq!(searched_first(Path::new("mine"), None).unwrap(), "mine");
    }
}
