//! The catalogue of the models the server can download for the analysis (ADR-018): where
//! each comes from, how large it is, its checksum and the terms its source states.

use crate::stems::SplitModel;

/// The terms a model is offered under, as its source states them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelTerms {
    /// Stated by the author to be for scientific purposes only.
    ResearchOnly,
}

impl ModelTerms {
    /// Its name in requests.
    pub const fn id(self) -> &'static str {
        match self {
            Self::ResearchOnly => "research_only",
        }
    }
}

/// One model that can be downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelEntry {
    pub model: SplitModel,
    /// The weights file at its original source.
    pub url: String,
    pub bytes: u64,
    /// In lower-case hexadecimal.
    pub sha256: String,
    pub terms: ModelTerms,
}

const DEMUCS_SOURCE: &str = "https://dl.fbaipublicfiles.com/demucs/hybrid_transformer";

fn demucs(model: SplitModel, file: &str, bytes: u64, sha256: &str) -> ModelEntry {
    ModelEntry {
        model,
        url: format!("{DEMUCS_SOURCE}/{file}"),
        bytes,
        sha256: sha256.to_owned(),
        terms: ModelTerms::ResearchOnly,
    }
}

/// Every model there is to download.
pub fn model_catalogue() -> Vec<ModelEntry> {
    vec![
        demucs(
            SplitModel::DemucsFour,
            "955717e8-8726e21a.th",
            84_141_911,
            "8726e21a993978c7ba086d3872e7608d7d5bfca646ca4aca459ffda844faa8b4",
        ),
        demucs(
            SplitModel::DemucsSix,
            "5c90dfd2-34c22ccb.th",
            54_996_327,
            "34c22ccb381c6f9fdbf324f04e1e2fe21aaaf293f5ded163a162697ff9a02ddd",
        ),
    ]
}
