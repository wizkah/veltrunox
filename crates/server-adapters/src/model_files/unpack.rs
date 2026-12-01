//! Unpacks the downloaded packages of the graphics card into one folder, where each library
//! finds the others.

use super::{storage_failure, unless_cancelled};
use std::{
    fs::{self, File},
    io,
    path::Path,
};
use veltrunox_core::{GRAPHICS_CARD_COMPLETE, GRAPHICS_CARD_LIBRARIES};
use veltrunox_server_app::{Download, DownloadFailure};

/// The plain name the analysis program asks for on Linux.
const PLAIN_RUNTIME: &str = "libonnxruntime.so";
const NUMBERED_RUNTIME: &str = "libonnxruntime.so.1.";

/// Takes the libraries and their licences out of the packages in `folder` and removes the
/// packages. A package is a ZIP file.
pub(super) fn libraries(download: &Download, folder: &Path) -> Result<(), DownloadFailure> {
    let target = folder.join(GRAPHICS_CARD_LIBRARIES);
    let licenses = target.join("licenses");
    fs::create_dir_all(&licenses).map_err(storage_failure)?;
    for package in &download.entry.files {
        let archive = folder.join(package.name);
        let name = package.name.split('-').next().unwrap_or_default();
        let file = File::open(&archive).map_err(storage_failure)?;
        let mut zip = zip::ZipArchive::new(file).map_err(broken)?;
        for index in 0..zip.len() {
            unless_cancelled(download)?;
            let mut entry = zip.by_index(index).map_err(broken)?;
            if entry.is_dir() {
                continue;
            }
            // Only the last part of the name: nothing lands outside the folder.
            let path = entry.name().map_err(broken)?.into_owned();
            let base = path.rsplit(['/', '\\']).next().unwrap_or_default();
            let out = if is_library(base) {
                target.join(base)
            } else if is_license(base) {
                licenses.join(format!("{name}-{base}"))
            } else {
                continue;
            };
            let mut written = File::create(out).map_err(storage_failure)?;
            io::copy(&mut entry, &mut written).map_err(storage_failure)?;
        }
        drop(zip);
        fs::remove_file(archive).map_err(storage_failure)?;
    }
    name_plainly(&target).map_err(storage_failure)?;
    fs::write(folder.join(GRAPHICS_CARD_COMPLETE), []).map_err(storage_failure)
}

fn broken(error: impl std::fmt::Display) -> DownloadFailure {
    eprintln!("model download: {error}");
    DownloadFailure::Storage
}

/// `TensorRT` and the module for Python are not used and would only take room.
fn is_library(name: &str) -> bool {
    let extension = Path::new(name).extension();
    let library =
        extension.is_some_and(|found| found == "dll" || found == "so") || name.contains(".so.");
    library && !name.contains("tensorrt") && !name.contains("pybind")
}

fn is_license(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.starts_with("license") || name.starts_with("thirdpartynotices")
}

fn name_plainly(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with(NUMBERED_RUNTIME)
        {
            fs::rename(entry.path(), folder.join(PLAIN_RUNTIME))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::{Arc, atomic::AtomicBool};
    use veltrunox_core::{CatalogueModel, ModelEntry, ModelFile, ModelTerms};

    fn package(folder: &Path, name: &str, entries: &[&str]) {
        let mut zip = zip::ZipWriter::new(File::create(folder.join(name)).unwrap());
        for entry in entries {
            zip.start_file(*entry, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(entry.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn libraries_and_licences_lie_side_by_side_and_the_package_goes() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path();
        let name = "nvidia_thing-1.0-py3-none-any.whl";
        package(
            folder,
            name,
            &[
                "nvidia/bin/one.dll",
                "nvidia/lib/libtwo.so.13",
                "capi/libonnxruntime.so.1.32.0",
                "capi/libonnxruntime_providers_tensorrt.so",
                "capi/onnxruntime_pybind11_state.cpython-311.so",
                "thing.dist-info/License.txt",
                "thing/__init__.py",
                "../../outside.dll",
            ],
        );
        let download = Download {
            entry: ModelEntry {
                model: CatalogueModel::GraphicsCard,
                url: String::new(),
                files: vec![ModelFile {
                    name,
                    url: String::new(),
                    bytes: 0,
                    sha256: String::new(),
                }],
                terms: ModelTerms::Nvidia,
            },
            cancelled: Arc::new(AtomicBool::new(false)),
        };

        libraries(&download, folder).unwrap();

        let target = folder.join(GRAPHICS_CARD_LIBRARIES);
        let mut found: Vec<String> = fs::read_dir(&target)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                "complete",
                "libonnxruntime.so",
                "libtwo.so.13",
                "licenses",
                "one.dll",
                "outside.dll",
            ]
        );
        assert!(target.join("licenses/nvidia_thing-License.txt").is_file());
        assert!(!folder.join(name).exists());
        assert!(
            !directory
                .path()
                .parent()
                .unwrap()
                .join("outside.dll")
                .exists()
        );
    }
}
