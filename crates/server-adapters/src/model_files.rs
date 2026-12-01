//! The models of the analysis on disk, a folder per model, and fetching them from their
//! source (ADR-018). A model is there once its file is complete and has the right checksum.

mod unpack;

use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
pub use veltrunox_core::MODEL_FILE;
use veltrunox_core::{CatalogueModel, GRAPHICS_CARD_LIBRARIES, ModelFile};
use veltrunox_server_app::{Download, DownloadFailure, ModelStore, StorageError};

/// Present while the graphics card is to be left alone.
const GRAPHICS_CARD_OFF: &str = "graphics-card-off";

/// What the analysis program is told about the graphics card, with the models in
/// `directory`: an empty path to leave it alone, `None` to use what lies beside the
/// program.
pub(crate) fn graphics_card_folder(directory: &Path) -> Option<PathBuf> {
    if directory.join(GRAPHICS_CARD_OFF).is_file() {
        return Some(PathBuf::new());
    }
    let files = ModelFiles::new(directory);
    files
        .is_installed(CatalogueModel::GraphicsCard)
        .then(|| files.file(CatalogueModel::GraphicsCard, GRAPHICS_CARD_LIBRARIES))
}

/// Ends the name of a file that is still being written.
const PARTIAL: &str = "part";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// A source that sends nothing for this long has broken off.
const STALL_TIMEOUT: Duration = Duration::from_secs(30);

pub struct ModelFiles {
    directory: PathBuf,
}

impl ModelFiles {
    pub fn new(directory: &Path) -> Self {
        Self {
            directory: directory.to_owned(),
        }
    }

    fn folder(&self, model: CatalogueModel) -> PathBuf {
        self.directory.join(model.id())
    }

    /// Where the file of that name lies.
    fn file(&self, model: CatalogueModel, name: &str) -> PathBuf {
        name.split('/')
            .fold(self.folder(model), |path, part| path.join(part))
    }

    /// Removes what downloads left behind that did not come to an end, as when the program
    /// was ended during one.
    pub fn remove_leftovers(&self) {
        // Packages and half unpacked libraries are of no use.
        if !self.is_installed(CatalogueModel::GraphicsCard) {
            let _ = fs::remove_dir_all(self.folder(CatalogueModel::GraphicsCard));
        }
        for model in CatalogueModel::all() {
            for name in model.files() {
                let file = self.file(model, name);
                let Some(folder) = file.parent() else {
                    continue;
                };
                let Ok(entries) = fs::read_dir(folder) else {
                    continue;
                };
                for path in entries.flatten().map(|entry| entry.path()) {
                    if path.extension().is_some_and(|found| found == PARTIAL) {
                        let _ = fs::remove_file(path);
                    }
                }
                // Only removes a folder that holds nothing.
                let _ = fs::remove_dir(folder);
            }
            let _ = fs::remove_dir(self.folder(model));
        }
    }

    /// Fetches the model of `download` and keeps it if its files are those of the
    /// catalogue. `report` is told how many bytes have arrived. Blocks; on any failure
    /// nothing stays.
    pub fn fetch(&self, download: &Download, report: &dyn Fn(u64)) -> Result<(), DownloadFailure> {
        // Of its own, so that two programs never write to the same file.
        static FETCHES: AtomicU64 = AtomicU64::new(0);
        let model = download.entry.model;
        let mut before = 0;
        let mut outcome = Ok(());
        for file in &download.entry.files {
            let target = self.file(model, file.name);
            let partial = target.with_file_name(format!(
                "{MODEL_FILE}.{}-{}.{PARTIAL}",
                std::process::id(),
                FETCHES.fetch_add(1, Ordering::Relaxed)
            ));
            outcome = receive(file, download, &partial, &|bytes| report(before + bytes))
                .and_then(|()| fs::rename(&partial, &target).map_err(storage_failure));
            if outcome.is_err() {
                let _ = fs::remove_file(&partial);
                break;
            }
            before += file.bytes;
        }
        if outcome.is_ok() && model == CatalogueModel::GraphicsCard {
            outcome = unpack::libraries(download, &self.folder(model));
        }
        if outcome.is_err() {
            // The model was not there before, or nothing would have been fetched.
            let _ = fs::remove_dir_all(self.folder(model));
        }
        outcome
    }
}

impl ModelStore for ModelFiles {
    fn is_installed(&self, model: CatalogueModel) -> bool {
        model
            .files()
            .iter()
            .all(|name| self.file(model, name).is_file())
    }

    fn delete(&self, model: CatalogueModel) -> Result<(), StorageError> {
        match fs::remove_dir_all(self.folder(model)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(StorageError(error.to_string()))
            }
            _ => Ok(()),
        }
    }

    fn graphics_card_enabled(&self) -> bool {
        !self.directory.join(GRAPHICS_CARD_OFF).is_file()
    }

    fn set_graphics_card_enabled(&self, enabled: bool) -> Result<(), StorageError> {
        let marker = self.directory.join(GRAPHICS_CARD_OFF);
        let written = if enabled {
            match fs::remove_file(marker) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                other => other,
            }
        } else {
            fs::create_dir_all(&self.directory).and_then(|()| fs::write(marker, []))
        };
        written.map_err(|error| StorageError(error.to_string()))
    }
}

fn network_failure(error: impl std::fmt::Display) -> DownloadFailure {
    eprintln!("model download: {error}");
    DownloadFailure::Network
}

fn storage_failure(error: io::Error) -> DownloadFailure {
    eprintln!("model download: {error}");
    DownloadFailure::Storage
}

fn unless_cancelled(download: &Download) -> Result<(), DownloadFailure> {
    if download.cancelled.load(Ordering::Relaxed) {
        return Err(DownloadFailure::Cancelled);
    }
    Ok(())
}

/// Writes one file of the model from its source to `target` and checks it.
fn receive(
    entry: &ModelFile,
    download: &Download,
    target: &Path,
    report: &dyn Fn(u64),
) -> Result<(), DownloadFailure> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        // For the blocking client this limits each wait, not the whole download.
        .timeout(STALL_TIMEOUT)
        .build()
        .map_err(network_failure)?;
    let mut response = client
        .get(&entry.url)
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(network_failure)?;
    if let Some(folder) = target.parent() {
        fs::create_dir_all(folder).map_err(storage_failure)?;
    }
    let mut file = File::create(target).map_err(storage_failure)?;
    let mut hash = Sha256::new();
    let mut received = 0_u64;
    let mut block = vec![0u8; 1 << 16];
    loop {
        unless_cancelled(download)?;
        let read = response.read(&mut block).map_err(network_failure)?;
        if read == 0 {
            break;
        }
        received += read as u64;
        // A source that sends more is not allowed to fill the disk.
        if received > entry.bytes {
            return Err(DownloadFailure::Checksum);
        }
        hash.update(&block[..read]);
        file.write_all(&block[..read]).map_err(storage_failure)?;
        report(received);
    }
    if received < entry.bytes {
        return Err(network_failure("the file ended early"));
    }
    let sum: String = hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if sum != entry.sha256 {
        eprintln!("model download: {} has the checksum {sum}", entry.url);
        return Err(DownloadFailure::Checksum);
    }
    unless_cancelled(download)?;
    file.sync_all().map_err(storage_failure)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_is_used_where_its_libraries_are_unless_switched_off() {
        let directory = tempfile::tempdir().unwrap();
        let models = directory.path();
        let files = ModelFiles::new(models);
        // Nothing said: what lies beside the program counts.
        assert!(files.graphics_card_enabled());
        assert_eq!(graphics_card_folder(models), None);

        let libraries = models.join("cuda/libraries");
        fs::create_dir_all(&libraries).unwrap();
        fs::write(libraries.join("complete"), []).unwrap();
        assert_eq!(graphics_card_folder(models), Some(libraries.clone()));

        files.set_graphics_card_enabled(false).unwrap();
        assert!(!files.graphics_card_enabled());
        assert_eq!(graphics_card_folder(models), Some(PathBuf::new()));

        files.set_graphics_card_enabled(true).unwrap();
        files.set_graphics_card_enabled(true).unwrap();
        assert_eq!(graphics_card_folder(models), Some(libraries));
    }

    #[test]
    fn libraries_that_were_not_unpacked_to_the_end_are_removed() {
        let directory = tempfile::tempdir().unwrap();
        let half = directory.path().join("cuda/libraries");
        fs::create_dir_all(&half).unwrap();
        fs::write(half.join("one.dll"), []).unwrap();

        ModelFiles::new(directory.path()).remove_leftovers();

        assert!(!directory.path().join("cuda").exists());
    }
}
