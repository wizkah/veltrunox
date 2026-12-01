//! ONNX Runtime on the processor, on every system (ADR-018), and with it the mask network
//! of a RoFormer model. `ORT_DYLIB_PATH` names the library of ONNX Runtime.

use crate::AnalyzerError;
use crate::roformer::Masker;
use ort::{environment::Environment, ep, session::Session, value::Tensor};
use std::{path::Path, sync::OnceLock};

pub struct MaskNetwork {
    session: Session,
}

pub(super) fn failed(error: impl std::fmt::Display) -> AnalyzerError {
    AnalyzerError::Runtime(error.to_string())
}

/// ONNX Runtime allows one environment per process.
pub(super) fn environment() -> Result<&'static Environment, AnalyzerError> {
    static ENVIRONMENT: OnceLock<Environment> = OnceLock::new();
    if let Some(environment) = ENVIRONMENT.get() {
        return Ok(environment);
    }
    let environment = ort::init().build().map_err(failed)?;
    Ok(ENVIRONMENT.get_or_init(|| environment))
}

/// Opens `graph`, the exported `graph.onnx` with its weights beside it, on the processor.
pub(super) fn session(graph: &Path) -> Result<Session, AnalyzerError> {
    // Left to itself the system may find another, older library of that name.
    if std::env::var_os("ORT_DYLIB_PATH").is_none() {
        return Err(AnalyzerError::Runtime(
            "ONNX Runtime was not delivered with this program".into(),
        ));
    }
    let environment = environment()?;
    // The arena keeps what one run needed for good; the runs are few and large.
    let processor = ep::CPU::default().with_arena_allocator(false).build();
    Session::builder(environment)
        .map_err(failed)?
        .with_execution_providers([processor])
        .map_err(failed)?
        .commit_from_file(graph)
        .map_err(failed)
}

impl MaskNetwork {
    pub fn load(graph: &Path) -> Result<Self, AnalyzerError> {
        Ok(Self {
            session: session(graph)?,
        })
    }
}

impl Masker for MaskNetwork {
    fn masks(&mut self, spectrum: Vec<f32>, shape: [usize; 4]) -> Result<Vec<f32>, AnalyzerError> {
        let spectrum = Tensor::from_array((shape, spectrum)).map_err(failed)?;
        let results = self
            .session
            .run(ort::inputs!["spectrum" => spectrum])
            .map_err(failed)?;
        let (_, masks) = results["masks"]
            .try_extract_tensor::<f32>()
            .map_err(failed)?;
        Ok(masks.to_vec())
    }
}
