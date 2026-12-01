//! The catalogue of the models the server can download for the analysis (ADR-018): where
//! each comes from, how large it is, its checksum and the terms its source states.

use crate::graphics_card::{GRAPHICS_CARD_COMPLETE, GRAPHICS_CARD_ID, libraries};
use crate::stems::SplitModel;

/// The weights file of a model of one file, within the folder of the model.
pub const MODEL_FILE: &str = "original.th";
const STRUCTURE_ID: &str = "structure";
/// The folds of the structure model, each with weights of its own.
const STRUCTURE_FILES: [&str; 8] = [
    "fold0/original.th",
    "fold1/original.th",
    "fold2/original.th",
    "fold3/original.th",
    "fold4/original.th",
    "fold5/original.th",
    "fold6/original.th",
    "fold7/original.th",
];

/// A model the analysis uses: one that splits, or the one that finds the song structure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CatalogueModel {
    Split(SplitModel),
    Structure,
    /// Not a network: what Demucs needs on an `NVIDIA` card.
    GraphicsCard,
}

impl CatalogueModel {
    pub fn all() -> impl Iterator<Item = Self> {
        SplitModel::ALL
            .into_iter()
            .map(Self::Split)
            .chain([Self::Structure, Self::GraphicsCard])
    }

    /// Its name in requests, for the analysis program and of its folder.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Split(model) => model.id(),
            Self::Structure => STRUCTURE_ID,
            Self::GraphicsCard => GRAPHICS_CARD_ID,
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::all().find(|model| model.id() == id)
    }

    /// The files within its folder that show it is there, with `/` between folder and
    /// name.
    pub const fn files(self) -> &'static [&'static str] {
        match self {
            Self::Split(_) => &[MODEL_FILE],
            Self::Structure => &STRUCTURE_FILES,
            Self::GraphicsCard => &[GRAPHICS_CARD_COMPLETE],
        }
    }

    /// Whether a machine with that much physical memory is offered the model.
    pub const fn fits_in(self, memory_bytes: u64) -> bool {
        match self {
            Self::Split(model) => model.fits_in(memory_bytes),
            Self::Structure | Self::GraphicsCard => true,
        }
    }
}

impl From<SplitModel> for CatalogueModel {
    fn from(model: SplitModel) -> Self {
        Self::Split(model)
    }
}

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
    /// The Apache License 2.0.
    Apache,
    /// Creative Commons Attribution-NonCommercial-ShareAlike 4.0.
    CcByNcSa,
    /// `NVIDIA`'s own terms for its libraries.
    Nvidia,
}

impl ModelTerms {
    /// Its name in requests.
    pub const fn id(self) -> &'static str {
        match self {
            Self::ResearchOnly => "research_only",
            Self::NotStated => "not_stated",
            Self::Unknown => "unknown",
            Self::Mit => "mit",
            Self::Apache => "apache_2",
            Self::CcByNcSa => "cc_by_nc_sa",
            Self::Nvidia => "nvidia",
        }
    }
}

/// One file of a model at its original source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFile {
    /// Within the folder of the model: one of `CatalogueModel::files`, or a package that
    /// is unpacked and then removed.
    pub name: &'static str,
    pub url: String,
    pub bytes: u64,
    /// In lower-case hexadecimal.
    pub sha256: String,
}

/// One model that can be downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelEntry {
    pub model: CatalogueModel,
    /// Where it comes from, as it is shown.
    pub url: String,
    pub files: Vec<ModelFile>,
    pub terms: ModelTerms,
}

impl ModelEntry {
    /// The size of the download.
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }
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
        model: CatalogueModel::Split(model),
        url: url.clone(),
        files: vec![ModelFile {
            name: MODEL_FILE,
            url,
            bytes,
            sha256: sha256.to_owned(),
        }],
        terms,
    }
}

const STRUCTURE_SOURCE: &str = "https://huggingface.co/taejunkim/allinone";
const STRUCTURE_FOLD_BYTES: u64 = 1_400_571;
/// The published name and checksum of each fold.
const STRUCTURE_FOLDS: [(&str, &str); 8] = [
    (
        "harmonix-fold0-0vra4ys2.pth",
        "0db596dfb0995f41d62f6267d76a9d54c046f1649bd35e1dbeca0c5f9a7b8acd",
    ),
    (
        "harmonix-fold1-3ozjhtsj.pth",
        "607b4864eaabccd4f6951410d5ea6676666ad1cfa6ce2e18bc99f3824b77c3b7",
    ),
    (
        "harmonix-fold2-gmgo0nsy.pth",
        "67c28ec7ca612d365e5fcb152f6530eb53e34c4303940afb30fd17a295c958a4",
    ),
    (
        "harmonix-fold3-i92b7m8p.pth",
        "446d05672b2669cdb7d9b8bbbc228a4f3592484335a7995cca89a744e3950ddc",
    ),
    (
        "harmonix-fold4-1bql5qo0.pth",
        "96327222ab9b33c005388b788ba602f529aa03cc4dde1c859c011f1004490493",
    ),
    (
        "harmonix-fold5-x4z5zeef.pth",
        "c87f162a1090290bcbb863688746784919cf912c56744fb3d81a1a7dba3b114e",
    ),
    (
        "harmonix-fold6-x7t226rq.pth",
        "13e7e639bf30fcd3fa049ad863088773a4e57b06d7c68581385b3ef625c60688",
    ),
    (
        "harmonix-fold7-qwwskhg6.pth",
        "b888b7fba95efa3d5a37ca013fe7efe2741621ea9ca335e6b2723e4fd0fade57",
    ),
];

fn structure() -> ModelEntry {
    ModelEntry {
        model: CatalogueModel::Structure,
        url: STRUCTURE_SOURCE.to_owned(),
        files: STRUCTURE_FILES
            .into_iter()
            .zip(STRUCTURE_FOLDS)
            .map(|(name, (published, sha256))| ModelFile {
                name,
                url: format!("{STRUCTURE_SOURCE}/resolve/main/{published}"),
                bytes: STRUCTURE_FOLD_BYTES,
                sha256: sha256.to_owned(),
            })
            .collect(),
        terms: ModelTerms::CcByNcSa,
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
            SplitModel::MelBandFour,
            format!(
                "{HUGGING_FACE}/SYH99999/MelBandRoformer4StemFTLarge/resolve/main/\
                 MelBandRoformer4StemFTLarge.ckpt"
            ),
            3_764_030_874,
            "590358e6abe3255d87d7173ca2e4005de082f14cbb466ea4c5ffedbcc3964506",
            ModelTerms::Apache,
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
        structure(),
        libraries(),
    ]
}
