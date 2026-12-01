//! The models of the analysis (ADR-018): the endpoints and what they exchange. All of them
//! are for administrators.

use serde::{Deserialize, Serialize};

/// The models there are to download (`GET`, `ModelListDto`).
pub const MODELS_PATH: &str = "/api/v1/models";
/// One installed model (`DELETE` removes it).
pub const MODEL_PATH: &str = "/api/v1/models/{id}";
/// The download of one model (`POST` starts it, `DELETE` cancels it).
pub const MODEL_DOWNLOAD_PATH: &str = "/api/v1/models/{id}/download";

/// Switches the use of the graphics card (`PUT`, `UseGraphicsCardDto`).
pub const GRAPHICS_CARD_PATH: &str = "/api/v1/graphics-card";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphicsCardDto {
    /// Whether it is used where it can be.
    pub enabled: bool,
    /// Whether what it needs is there.
    pub ready: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UseGraphicsCardDto {
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelListDto {
    /// Whether this server can download models at all.
    pub available: bool,
    pub models: Vec<ModelDto>,
    /// Absent where the server's machine has no card it could use.
    #[serde(default)]
    pub graphics_card: Option<GraphicsCardDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDto {
    /// The name of the model, as for splitting.
    pub id: String,
    /// The size of the download.
    pub bytes: u64,
    /// Where it is downloaded from.
    pub source: String,
    /// The code of the terms its source states.
    pub terms: String,
    pub state: ModelStateDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ModelStateDto {
    NotInstalled,
    Downloading { received: u64 },
    Installed,
    Failed { code: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_state_names_itself_and_what_belongs_to_it() {
        assert_eq!(
            serde_json::to_string(&ModelStateDto::Downloading { received: 5 }).unwrap(),
            r#"{"state":"downloading","received":5}"#
        );
    }
}
