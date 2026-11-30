//! The models of the analysis on disk, a folder per model, and fetching them from their
//! source (ADR-018). A model is there once its file is complete and has the right checksum.

use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use veltrunox_core::SplitModel;
use veltrunox_server_app::{Download, DownloadFailure, ModelStore, StorageError};

/// The weights file of a model as its source has it.
pub const MODEL_FILE: &str = "original.th";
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

    fn folder(&self, model: SplitModel) -> PathBuf {
        self.directory.join(model.id())
    }

    /// Removes what downloads left behind that did not come to an end, as when the program
    /// was ended during one.
    pub fn remove_leftovers(&self) {
        for model in SplitModel::ALL {
            let folder = self.folder(model);
            let Ok(entries) = fs::read_dir(&folder) else {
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
    }

    /// Fetches the model of `download` and keeps it if it is the file of the catalogue.
    /// `report` is told how many bytes have arrived. Blocks; on any failure nothing stays.
    pub fn fetch(&self, download: &Download, report: &dyn Fn(u64)) -> Result<(), DownloadFailure> {
        // Of its own, so that two programs never write to the same file.
        static FETCHES: AtomicU64 = AtomicU64::new(0);
        let folder = self.folder(download.entry.model);
        let partial = folder.join(format!(
            "{MODEL_FILE}.{}-{}.{PARTIAL}",
            std::process::id(),
            FETCHES.fetch_add(1, Ordering::Relaxed)
        ));
        let outcome = receive(download, &partial, report)
            .and_then(|()| fs::rename(&partial, folder.join(MODEL_FILE)).map_err(storage_failure));
        if outcome.is_err() {
            let _ = fs::remove_file(&partial);
            let _ = fs::remove_dir(&folder);
        }
        outcome
    }
}

impl ModelStore for ModelFiles {
    fn is_installed(&self, model: SplitModel) -> bool {
        self.folder(model).join(MODEL_FILE).is_file()
    }

    fn delete(&self, model: SplitModel) -> Result<(), StorageError> {
        match fs::remove_dir_all(self.folder(model)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(StorageError(error.to_string()))
            }
            _ => Ok(()),
        }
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

/// Writes the file at the source of the model to `target` and checks it.
fn receive(
    download: &Download,
    target: &Path,
    report: &dyn Fn(u64),
) -> Result<(), DownloadFailure> {
    let entry = &download.entry;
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
