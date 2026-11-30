//! The catalogue of the models the server can download for the analysis (ADR-018): where
//! each comes from, how large it is, its checksum and the terms its source states.

use crate::stems::SplitModel;

/// The terms a model is offered under, as its source states them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelTerms {
    /// Stated by the author to be for scientific purposes only.
    ResearchOnly,
    /// The source states none.
    NotStated,
    /// What is offered is a copy; the terms of the original are not known.
    Unknown,
    /// The MIT License.
    Mit,
}

impl ModelTerms {
    /// Its name in requests.
    pub const fn id(self) -> &'static str {
        match self {
            Self::ResearchOnly => "research_only",
            Self::NotStated => "not_stated",
            Self::Unknown => "unknown",
            Self::Mit => "mit",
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

const BS_ROFORMER_SOURCE: &str =
    "https://github.com/ZFTurbo/Music-Source-Separation-Training/releases/download/v1.0.12";
const HUGGING_FACE: &str = "https://huggingface.co";

fn entry(
    model: SplitModel,
    url: String,
    bytes: u64,
    sha256: &str,
    terms: ModelTerms,
) -> ModelEntry {
    ModelEntry {
        model,
        url,
        bytes,
        sha256: sha256.to_owned(),
        terms,
    }
}

fn demucs(model: SplitModel, file: &str, bytes: u64, sha256: &str) -> ModelEntry {
    entry(
        model,
        format!("{DEMUCS_SOURCE}/{file}"),
        bytes,
        sha256,
        ModelTerms::ResearchOnly,
    )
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
        entry(
            SplitModel::RoformerFour,
            format!("{BS_ROFORMER_SOURCE}/model_bs_roformer_ep_17_sdr_9.6568.ckpt"),
            527_385_512,
            "3e9daecd70aaed5b5a0d1f861cc4d77eaa45afb3fc6301b1cf32c1be0f5868fb",
            ModelTerms::NotStated,
        ),
        entry(
            SplitModel::RoformerSix,
            format!("{HUGGING_FACE}/koidn/BS-RoFormer-SW-6stem/resolve/main/BS-Rofo-SW-Fixed.ckpt"),
            699_412_152,
            "24e7d35ee9c64415673d3fd33e06a67cac2c103c5df6267ba1576459c775916e",
            ModelTerms::Unknown,
        ),
        entry(
            SplitModel::Vocals,
            format!(
                "{HUGGING_FACE}/KimberleyJSN/melbandroformer/resolve/main/MelBandRoformer.ckpt"
            ),
            913_106_900,
            "87201f4d31afb5bc79993230fc49446918425574db48c01c405e44f365c7559e",
            ModelTerms::Mit,
        ),
    ]
}
