//! The models of the analysis (ADR-018): the port to the server's requests about them.

use crate::LinkError;
use std::future::Future;
use veltrunox_core::CatalogueModel;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelState {
    NotInstalled,
    Downloading {
        received: u64,
    },
    Installed,
    /// The code of why the last download failed.
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSummary {
    /// The name of the model, as for splitting.
    pub id: String,
    /// The size of the download.
    pub bytes: u64,
    pub source: String,
    /// The code of the terms its source states.
    pub terms: String,
    pub state: ModelState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelList {
    /// Whether the server can download models at all.
    pub available: bool,
    pub models: Vec<ModelSummary>,
}

/// Port: what an admin asks the server about its models.
pub trait ModelLink {
    fn fetch_models(&self) -> impl Future<Output = Result<ModelList, LinkError>>;
    /// Starts a download; it shows in the list.
    fn request_model_download(
        &self,
        model: CatalogueModel,
    ) -> impl Future<Output = Result<(), LinkError>>;
    fn cancel_model_download(
        &self,
        model: CatalogueModel,
    ) -> impl Future<Output = Result<(), LinkError>>;
    fn remove_model(&self, model: CatalogueModel) -> impl Future<Output = Result<(), LinkError>>;
}
