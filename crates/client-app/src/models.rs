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

/// The switch of the graphics card on the server's machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphicsCard {
    /// Whether it is used where it can be.
    pub enabled: bool,
    /// Whether what it needs is there.
    pub ready: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelList {
    /// Whether the server can download models at all.
    pub available: bool,
    pub models: Vec<ModelSummary>,
    /// Absent where the server's machine has no card it could use.
    pub graphics_card: Option<GraphicsCard>,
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
    fn use_graphics_card(&self, enabled: bool) -> impl Future<Output = Result<(), LinkError>>;
}
