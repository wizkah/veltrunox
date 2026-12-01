//! One fold of the structure model: ONNX Runtime on the processor, on every system
//! (ADR-018).

use super::masks::{failed, session};
use crate::AnalyzerError;
use crate::structure::Logits;
use ort::value::Tensor;
use std::path::Path;

/// Runs the fold on the spectrograms of `shape`, `[1, parts, frames, bands]`. The fold is
/// loaded for this one run and freed again.
pub fn structure_fold(
    graph: &Path,
    spectrograms: Vec<f32>,
    shape: [usize; 4],
) -> Result<Logits, AnalyzerError> {
    let mut session = session(graph)?;
    let spectrograms = Tensor::from_array((shape, spectrograms)).map_err(failed)?;
    let results = session
        .run(ort::inputs!["spectrogram" => spectrograms])
        .map_err(failed)?;
    let output = |name: &str| -> Result<Vec<f32>, AnalyzerError> {
        let (_, values) = results[name].try_extract_tensor::<f32>().map_err(failed)?;
        Ok(values.to_vec())
    };
    Ok(Logits {
        beat: output("beat")?,
        downbeat: output("downbeat")?,
        section: output("section")?,
        function: output("function")?,
    })
}
