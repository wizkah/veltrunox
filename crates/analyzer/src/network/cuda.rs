//! Demucs on an `NVIDIA` card: ONNX Runtime with CUDA, from the optional folder `cuda`
//! beside the program (ADR-018).

use super::masks::{environment, failed};
use super::{WAVE_SHAPE, spectrum_shape};
use crate::AnalyzerError;
use ort::{ep, session::Session, value::Tensor};
use std::path::Path;

pub struct CudaRuntime {
    session: Session,
}

impl CudaRuntime {
    pub fn load(graph: &Path) -> Result<Self, AnalyzerError> {
        // Taking graphics memory only as asked leaves more of it to others. A card that
        // cannot be used is an error, not a silent run on the processor.
        let card = ep::CUDA::default()
            .with_arena_extend_strategy(ep::ArenaExtendStrategy::SameAsRequested)
            .with_conv_algorithm_search(ep::cuda::ConvAlgorithmSearch::Heuristic)
            .build()
            .error_on_failure();
        let session = Session::builder(environment()?)
            .map_err(failed)?
            .with_execution_providers([card])
            .map_err(failed)?
            .commit_from_file(graph)
            .map_err(failed)?;
        Ok(Self { session })
    }

    /// The spectra and the waves the network gives for the normalised inputs.
    pub fn run(
        &mut self,
        x: Vec<f32>,
        xt: Vec<f32>,
    ) -> Result<(Vec<f32>, Vec<f32>), AnalyzerError> {
        let results = self
            .session
            .run(ort::inputs![
                "x" => Tensor::from_array((spectrum_shape(), x)).map_err(failed)?,
                "xt" => Tensor::from_array((WAVE_SHAPE, xt)).map_err(failed)?,
            ])
            .map_err(failed)?;
        let (_, spectra) = results["x_out"]
            .try_extract_tensor::<f32>()
            .map_err(failed)?;
        let (_, waves) = results["xt_out"]
            .try_extract_tensor::<f32>()
            .map_err(failed)?;
        Ok((spectra.to_vec(), waves.to_vec()))
    }
}
