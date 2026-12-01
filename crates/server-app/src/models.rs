//! Use cases: the models of the analysis (ADR-018). Which of them are installed, and the
//! downloads on their way. Fetching is the adapter's matter: it gets a [`Download`], reports
//! how far it is and how it ended, and gives up when it is cancelled.

use crate::ports::{ModelStore, StorageError};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use veltrunox_core::{CatalogueModel, ModelEntry, Reason, Refusal};

/// Why a download did not give a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadFailure {
    /// The source could not be reached, refused or broke off.
    Network,
    /// What arrived is not the file of the catalogue.
    Checksum,
    /// It could not be written.
    Storage,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelState {
    Absent,
    Downloading {
        received: u64,
    },
    Installed,
    /// The last download failed.
    Failed(DownloadFailure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelStatus {
    pub entry: ModelEntry,
    pub state: ModelState,
}

/// A download that has been accepted and is to be carried out.
#[derive(Debug, Clone)]
pub struct Download {
    pub entry: ModelEntry,
    pub cancelled: Arc<AtomicBool>,
}

#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("there is no such model to download")]
    Unknown,
    #[error("the model is installed already")]
    Installed,
    #[error("the model is being downloaded")]
    Downloading,
    #[error("the model is not being downloaded")]
    NotDownloading,
    #[error("a splitting job needs the model")]
    InUse,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl Refusal for ModelError {
    fn reason(&self) -> Reason {
        let code = match self {
            Self::Unknown => "model_unknown",
            Self::Installed => "model_installed",
            Self::Downloading => "model_downloading",
            Self::NotDownloading => "model_not_downloading",
            Self::InUse => "model_in_use",
            Self::Storage(_) => "storage_failed",
        };
        Reason::new(self, code)
    }
}

enum Activity {
    Downloading {
        received: u64,
        cancelled: Arc<AtomicBool>,
    },
    Failed(DownloadFailure),
}

pub struct ModelService {
    entries: Vec<ModelEntry>,
    store: Arc<dyn ModelStore>,
    activities: Mutex<HashMap<CatalogueModel, Activity>>,
}

impl ModelService {
    /// Offers the models of `entries` and keeps them in `store`.
    pub fn new(entries: Vec<ModelEntry>, store: Arc<dyn ModelStore>) -> Self {
        Self {
            entries,
            store,
            activities: Mutex::default(),
        }
    }

    pub fn list(&self) -> Vec<ModelStatus> {
        let activities = self.activities();
        self.entries
            .iter()
            .map(|entry| ModelStatus {
                entry: entry.clone(),
                state: self.state(entry.model, activities.get(&entry.model)),
            })
            .collect()
    }

    fn state(&self, model: CatalogueModel, activity: Option<&Activity>) -> ModelState {
        match activity {
            Some(Activity::Downloading { received, .. }) => ModelState::Downloading {
                received: *received,
            },
            // It may have been installed by other means since the failure.
            _ if self.store.is_installed(model) => ModelState::Installed,
            Some(Activity::Failed(failure)) => ModelState::Failed(*failure),
            None => ModelState::Absent,
        }
    }

    pub fn graphics_card_enabled(&self) -> bool {
        self.store.graphics_card_enabled()
    }

    /// Whether the graphics card is used from the next job on.
    pub fn set_graphics_card_enabled(&self, enabled: bool) -> Result<(), ModelError> {
        Ok(self.store.set_graphics_card_enabled(enabled)?)
    }

    /// Whether its libraries have been downloaded.
    pub fn graphics_card_installed(&self) -> bool {
        self.store.is_installed(CatalogueModel::GraphicsCard)
    }

    /// Accepts the download of a model that is neither installed nor on its way.
    pub fn start(&self, model: CatalogueModel) -> Result<Download, ModelError> {
        let entry = self.entry(model)?.clone();
        let mut activities = self.activities();
        if matches!(activities.get(&model), Some(Activity::Downloading { .. })) {
            return Err(ModelError::Downloading);
        }
        if self.store.is_installed(model) {
            return Err(ModelError::Installed);
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        activities.insert(
            model,
            Activity::Downloading {
                received: 0,
                cancelled: cancelled.clone(),
            },
        );
        Ok(Download { entry, cancelled })
    }

    pub fn progress(&self, model: CatalogueModel, bytes: u64) {
        if let Some(Activity::Downloading { received, .. }) = self.activities().get_mut(&model) {
            *received = bytes;
        }
    }

    pub fn finish(&self, model: CatalogueModel, outcome: Result<(), DownloadFailure>) {
        let mut activities = self.activities();
        match outcome {
            Ok(()) | Err(DownloadFailure::Cancelled) => activities.remove(&model),
            Err(failure) => activities.insert(model, Activity::Failed(failure)),
        };
    }

    /// Asks the download to give up; it shows as downloading until it has.
    pub fn cancel(&self, model: CatalogueModel) -> Result<(), ModelError> {
        self.entry(model)?;
        match self.activities().get(&model) {
            Some(Activity::Downloading { cancelled, .. }) => {
                cancelled.store(true, Ordering::Relaxed);
                Ok(())
            }
            _ => Err(ModelError::NotDownloading),
        }
    }

    /// `needed` says whether a splitting job waits for the model or uses it.
    pub fn delete(&self, model: CatalogueModel, needed: bool) -> Result<(), ModelError> {
        self.entry(model)?;
        let mut activities = self.activities();
        if matches!(activities.get(&model), Some(Activity::Downloading { .. })) {
            return Err(ModelError::Downloading);
        }
        if needed {
            return Err(ModelError::InUse);
        }
        self.store.delete(model)?;
        activities.remove(&model);
        Ok(())
    }

    fn entry(&self, model: CatalogueModel) -> Result<&ModelEntry, ModelError> {
        self.entries
            .iter()
            .find(|entry| entry.model == model)
            .ok_or(ModelError::Unknown)
    }

    fn activities(&self) -> MutexGuard<'_, HashMap<CatalogueModel, Activity>> {
        self.activities
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    use veltrunox_core::{SplitModel, model_catalogue};

    #[derive(Default)]
    struct FakeStore(Mutex<HashSet<CatalogueModel>>);

    impl ModelStore for FakeStore {
        fn is_installed(&self, model: CatalogueModel) -> bool {
            self.0.lock().unwrap().contains(&model)
        }

        fn delete(&self, model: CatalogueModel) -> Result<(), StorageError> {
            self.0.lock().unwrap().remove(&model);
            Ok(())
        }

        fn graphics_card_enabled(&self) -> bool {
            true
        }

        fn set_graphics_card_enabled(&self, _: bool) -> Result<(), StorageError> {
            Ok(())
        }
    }

    const MODEL: CatalogueModel = CatalogueModel::Split(SplitModel::DemucsFour);

    fn service() -> (ModelService, Arc<FakeStore>) {
        let store = Arc::new(FakeStore::default());
        (ModelService::new(model_catalogue(), store.clone()), store)
    }

    fn state(service: &ModelService) -> ModelState {
        service.list()[0].state
    }

    #[test]
    fn a_download_shows_its_progress_and_ends_installed() {
        let (service, store) = service();
        assert_eq!(state(&service), ModelState::Absent);

        service.start(MODEL).unwrap();
        service.progress(MODEL, 5);
        assert_eq!(state(&service), ModelState::Downloading { received: 5 });
        assert!(matches!(service.start(MODEL), Err(ModelError::Downloading)));

        store.0.lock().unwrap().insert(MODEL);
        service.finish(MODEL, Ok(()));
        assert_eq!(state(&service), ModelState::Installed);
        assert!(matches!(service.start(MODEL), Err(ModelError::Installed)));
    }

    #[test]
    fn a_failed_download_is_reported_and_may_be_tried_again() {
        let (service, _) = service();
        service.start(MODEL).unwrap();
        service.finish(MODEL, Err(DownloadFailure::Checksum));
        assert_eq!(
            state(&service),
            ModelState::Failed(DownloadFailure::Checksum)
        );
        assert!(service.start(MODEL).is_ok());
    }

    #[test]
    fn a_cancelled_download_leaves_the_model_absent() {
        let (service, _) = service();
        assert!(matches!(
            service.cancel(MODEL),
            Err(ModelError::NotDownloading)
        ));
        let download = service.start(MODEL).unwrap();

        service.cancel(MODEL).unwrap();

        assert!(download.cancelled.load(Ordering::Relaxed));
        assert_eq!(state(&service), ModelState::Downloading { received: 0 });
        service.finish(MODEL, Err(DownloadFailure::Cancelled));
        assert_eq!(state(&service), ModelState::Absent);
    }

    #[test]
    fn a_model_that_is_needed_or_on_its_way_is_not_deleted() {
        let (service, store) = service();
        service.start(MODEL).unwrap();
        assert!(matches!(
            service.delete(MODEL, false),
            Err(ModelError::Downloading)
        ));
        service.finish(MODEL, Ok(()));
        store.0.lock().unwrap().insert(MODEL);

        assert!(matches!(
            service.delete(MODEL, true),
            Err(ModelError::InUse)
        ));
        service.delete(MODEL, false).unwrap();
        assert_eq!(state(&service), ModelState::Absent);
    }

    #[test]
    fn a_model_outside_the_catalogue_is_unknown() {
        // A server that offers nothing to download.
        let service = ModelService::new(Vec::new(), Arc::new(FakeStore::default()));
        assert!(matches!(service.start(MODEL), Err(ModelError::Unknown)));
        assert!(matches!(
            service.delete(MODEL, false),
            Err(ModelError::Unknown)
        ));
    }
}
