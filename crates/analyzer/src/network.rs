//! One segment through the network of Demucs v4: transforms and normalisation around the
//! exported graph, which the runtime of the system computes (ADR-018).

mod folds;
mod masks;
#[cfg_attr(target_os = "macos", path = "network/runtime_coreml.rs")]
#[cfg_attr(not(target_os = "macos"), path = "network/runtime_openvino.rs")]
mod runtime;

pub use folds::structure_fold;
pub use masks::MaskNetwork;

use crate::AnalyzerError;
use crate::audio::{CHANNELS, Stereo};
use crate::demucs::{Model, SEGMENT, Segmenter, spread};
use crate::spectrum::{BINS, Transform, frames_of};
use runtime::Runtime;
use std::path::Path;

/// Shape of the spectra the graph takes: batch, real and imaginary part per channel, bins,
/// frames.
fn spectrum_shape() -> [usize; 4] {
    [1, 2 * CHANNELS, BINS, frames_of(SEGMENT)]
}

/// Shape of the waves the graph takes.
const WAVE_SHAPE: [usize; 3] = [1, CHANNELS, SEGMENT];

pub struct Network {
    runtime: Runtime,
    transform: Transform,
    sources: usize,
}

impl Network {
    /// `graph` is the exported `graph.onnx` with its weights beside it.
    pub fn load(graph: &Path, model: Model) -> Result<Self, AnalyzerError> {
        Ok(Self {
            runtime: Runtime::load(graph)?,
            transform: Transform::new(),
            sources: model.sources().len(),
        })
    }
}

impl Segmenter for Network {
    fn separate(&mut self, segment: &Stereo) -> Result<Vec<Stereo>, AnalyzerError> {
        let plane = BINS * frames_of(SEGMENT);
        // Per channel the real and then the imaginary part.
        let mut x = vec![0.0f32; 2 * CHANNELS * plane];
        for (channel, signal) in segment.iter().enumerate() {
            let (real, imaginary) = x[2 * channel * plane..][..2 * plane].split_at_mut(plane);
            self.transform.spectrogram(signal, real, imaginary);
        }
        let mut xt: Vec<f32> = segment.concat();
        let (mean, deviation) = spread(x.iter());
        let (mean_t, deviation_t) = spread(xt.iter());
        x.iter_mut()
            .for_each(|v| *v = (*v - mean) / (1e-5 + deviation));
        xt.iter_mut()
            .for_each(|v| *v = (*v - mean_t) / (1e-5 + deviation_t));

        let (spectra, waves) = self.runtime.run(x, xt)?;
        if spectra.len() != self.sources * 2 * CHANNELS * plane
            || waves.len() != self.sources * CHANNELS * SEGMENT
        {
            return Err(AnalyzerError::Model(
                "the network has another number of sources".into(),
            ));
        }
        let restored =
            |values: &[f32]| -> Vec<f32> { values.iter().map(|v| v * deviation + mean).collect() };
        Ok((0..self.sources)
            .map(|source| {
                std::array::from_fn(|channel| {
                    let at = (source * 2 * CHANNELS + 2 * channel) * plane;
                    let real = restored(&spectra[at..at + plane]);
                    let imaginary = restored(&spectra[at + plane..at + 2 * plane]);
                    let mut signal = self.transform.signal(&real, &imaginary, SEGMENT);
                    let direct = &waves[(source * CHANNELS + channel) * SEGMENT..][..SEGMENT];
                    for (sample, wave) in signal.iter_mut().zip(direct) {
                        *sample += wave * deviation_t + mean_t;
                    }
                    signal
                })
            })
            .collect())
    }
}
