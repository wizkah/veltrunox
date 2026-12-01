//! The models of a running server: the use cases, and a thread for each download.

use crate::model_files::ModelFiles;
use std::{sync::Arc, thread};
use veltrunox_core::{CatalogueModel, ModelEntry};
use veltrunox_server_app::{ModelError, ModelService, PlaybackBroadcast};

pub struct Models {
    pub(crate) service: Arc<ModelService>,
    files: Arc<ModelFiles>,
    broadcast: Arc<dyn PlaybackBroadcast>,
    /// Whether the libraries of the graphics card came with the program.
    delivered_card: bool,
}

impl Models {
    pub(crate) fn new(
        entries: Vec<ModelEntry>,
        files: ModelFiles,
        broadcast: Arc<dyn PlaybackBroadcast>,
        delivered_card: bool,
    ) -> Self {
        files.remove_leftovers();
        let files = Arc::new(files);
        Self {
            service: Arc::new(ModelService::new(entries, files.clone())),
            files,
            broadcast,
            delivered_card,
        }
    }

    /// The switch of the graphics card, if there is a card to switch: whether it is on,
    /// and whether its libraries are there.
    pub(crate) fn graphics_card(&self) -> Option<(bool, bool)> {
        let installed = self.service.graphics_card_installed();
        let offered = self
            .service
            .list()
            .iter()
            .any(|status| status.entry.model == CatalogueModel::GraphicsCard);
        (offered || self.delivered_card).then(|| {
            let ready = installed || self.delivered_card;
            (self.service.graphics_card_enabled(), ready)
        })
    }

    /// Starts the download of a model; it runs on after this returns.
    pub(crate) fn download(&self, model: CatalogueModel) -> Result<(), ModelError> {
        let download = self.service.start(model)?;
        let (service, files, broadcast) = (
            self.service.clone(),
            self.files.clone(),
            self.broadcast.clone(),
        );
        thread::spawn(move || {
            let outcome = files.fetch(&download, &|bytes| service.progress(model, bytes));
            service.finish(model, outcome);
            // What can be split with may have changed.
            broadcast.library_changed();
        });
        Ok(())
    }

    pub(crate) fn delete(&self, model: CatalogueModel, needed: bool) -> Result<(), ModelError> {
        self.service.delete(model, needed)?;
        self.broadcast.library_changed();
        Ok(())
    }
}
