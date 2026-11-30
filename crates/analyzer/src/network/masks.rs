//! The mask network of a RoFormer model: ONNX Runtime on the processor, on every system
//! (ADR-018). `ORT_DYLIB_PATH` names the library of ONNX Runtime.

use crate::AnalyzerError;
use crate::roformer::Masker;
use ort::{ep, session::Session, value::Tensor};
use std::path::Path;

pub struct MaskNetwork {
    session: Session,
}

fn failed(error: impl std::fmt::Display) -> AnalyzerError {
    AnalyzerError::Runtime(error.to_string())
}

impl MaskNetwork {
    /// `graph` is the exported `graph.onnx` with its weights beside it.
    pub fn load(graph: &Path) -> Result<Self, AnalyzerError> {
        // Left to itself the system may find another, older library of that name.
        if std::env::var_os("ORT_DYLIB_PATH").is_none() {
            return Err(AnalyzerError::Runtime(
                "ONNX Runtime was not delivered with this program".into(),
            ));
        }
        let environment = ort::init().build().map_err(failed)?;
        // The arena keeps what a chunk needed for good; the chunks are few and large.
        let processor = ep::CPU::default().with_arena_allocator(false).build();
        let session = Session::builder(&environment)
            .map_err(failed)?
            .with_execution_providers([processor])
            .map_err(failed)?
            .commit_from_file(graph)
            .map_err(failed)?;
        Ok(Self { session })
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
