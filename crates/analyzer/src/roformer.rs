//! BS-RoFormer and Mel-Band RoFormer for a whole recording: overlapping chunks, each
//! through the transform, the exported mask network and the transform back.

use crate::AnalyzerError;
use crate::audio::{CHANNELS, Stereo};
use crate::stft::Stft;
use rustfft::num_complex::Complex32;
use serde::Deserialize;
use std::{fs::File, io::BufReader, path::Path};

/// What is shipped beside the graph of a model as `model.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    /// What the network puts out, in the order of its masks.
    pub stems: Vec<String>,
    /// Samples of one chunk, a multiple of `hop`.
    pub chunk: usize,
    pub n_fft: usize,
    pub hop: usize,
    pub window: usize,
    /// The stems have nothing at the lowest frequency.
    pub zero_dc: bool,
}

const SETTINGS_FILE: &str = "model.json";
/// The stem that is what a model of one stem leaves over.
const REST: &str = "other";

impl Settings {
    /// Of the model shipped in `directory`.
    pub fn read(directory: &Path) -> Result<Self, AnalyzerError> {
        let broken = |detail: &dyn std::fmt::Display| {
            AnalyzerError::Model(format!("{SETTINGS_FILE}: {detail}"))
        };
        let file = File::open(directory.join(SETTINGS_FILE)).map_err(|e| broken(&e))?;
        let settings: Self =
            serde_json::from_reader(BufReader::new(file)).map_err(|e| broken(&e))?;
        let usable = settings.window == settings.n_fft
            && settings.hop > 0
            && settings.hop <= settings.n_fft / 2
            && settings.chunk > settings.n_fft
            && settings.chunk.is_multiple_of(settings.hop)
            && !settings.stems.is_empty();
        usable
            .then_some(settings)
            .ok_or_else(|| broken(&"these settings are not supported"))
    }
}

/// The mask network: the spectrum of a chunk, `[1, bins * channels, frames, 2]` with the
/// channels of a bin beside each other, to one mask of that shape per stem.
pub trait Masker {
    fn masks(&mut self, spectrum: Vec<f32>, shape: [usize; 4]) -> Result<Vec<f32>, AnalyzerError>;
}

/// One chunk: from the mix to one signal per stem of the network.
struct Chunk<'a> {
    stft: Stft,
    settings: &'a Settings,
}

impl Chunk<'_> {
    fn separate(
        &self,
        masker: &mut dyn Masker,
        piece: &Stereo,
    ) -> Result<Vec<Stereo>, AnalyzerError> {
        let frames = self.stft.frames_of(self.settings.chunk);
        let rows = self.stft.bins() * CHANNELS;
        let at = |row: usize, frame: usize| (row * frames + frame) * 2;
        let mut spectrum = vec![0.0f32; rows * frames * 2];
        for (channel, signal) in piece.iter().enumerate() {
            self.stft.forward(signal, |bin, frame, value| {
                let start = at(bin * CHANNELS + channel, frame);
                spectrum[start..start + 2].copy_from_slice(&[value.re, value.im]);
            });
        }
        let masks = masker.masks(spectrum.clone(), [1, rows, frames, 2])?;
        if masks.len() != self.settings.stems.len() * spectrum.len() {
            return Err(AnalyzerError::Model(
                "the network has another number of stems".into(),
            ));
        }
        let complex =
            |values: &[f32], start: usize| Complex32::new(values[start], values[start + 1]);
        Ok(masks
            .chunks_exact(spectrum.len())
            .map(|mask| {
                std::array::from_fn(|channel| {
                    self.stft.inverse(frames, |bin, frame| {
                        if bin == 0 && self.settings.zero_dc {
                            return Complex32::default();
                        }
                        let start = at(bin * CHANNELS + channel, frame);
                        complex(&spectrum, start) * complex(mask, start)
                    })
                })
            })
            .collect())
    }
}

/// Fades where neighbouring chunks overlap.
fn window_of(chunk: usize, overlap: usize) -> Vec<f32> {
    let mut window = vec![1.0f32; chunk];
    for n in 0..overlap {
        let fade = (n + 1) as f32 / (overlap + 1) as f32;
        window[n] = fade;
        window[chunk - 1 - n] = fade;
    }
    window
}

/// Splits `mix` (44.1 kHz) into the stems of the model, each as long as the mix. A model of
/// one stem also gives the rest. `report` is told which fraction is done.
pub fn separate(
    masker: &mut dyn Masker,
    mix: &Stereo,
    settings: &Settings,
    report: &dyn Fn(f32),
) -> Result<Vec<(String, Stereo)>, AnalyzerError> {
    let length = mix[0].len();
    let chunk = settings.chunk;
    let overlap = chunk / 4;
    let step = chunk - overlap;
    let network = Chunk {
        stft: Stft::new(settings.n_fft, settings.hop),
        settings,
    };
    let window = window_of(chunk, overlap);
    // The recording starts at `overlap` of a signal that is silent around it, so that its
    // ends are not at the edge of a chunk. The sums cover the recording only.
    let silent = || -> Stereo { std::array::from_fn(|_| vec![0.0; length]) };
    let mut total: Vec<Stereo> = settings.stems.iter().map(|_| silent()).collect();
    let mut weight = vec![0.0f32; length];
    for start in (0..length + overlap).step_by(step) {
        let piece: Stereo = std::array::from_fn(|channel| {
            (start..start + chunk)
                .map(|at| {
                    at.checked_sub(overlap)
                        .and_then(|i| mix[channel].get(i))
                        .copied()
                        .unwrap_or_default()
                })
                .collect()
        });
        let separated = network.separate(masker, &piece)?;
        // The part of the chunk that lies on the recording.
        let from = start.max(overlap);
        let to = (start + chunk).min(overlap + length);
        for at in from..to {
            weight[at - overlap] += window[at - start];
        }
        for (sum, found) in total.iter_mut().zip(&separated) {
            for channel in 0..CHANNELS {
                for at in from..to {
                    sum[channel][at - overlap] += found[channel][at - start] * window[at - start];
                }
            }
        }
        report(((start + step) as f32 / (length + overlap) as f32).min(1.0));
    }
    for stem in &mut total {
        for signal in stem.iter_mut() {
            for (sample, weight) in signal.iter_mut().zip(&weight) {
                *sample /= weight.max(1e-8);
            }
        }
    }
    let mut stems: Vec<(String, Stereo)> = settings.stems.iter().cloned().zip(total).collect();
    if let [(_, only)] = stems.as_slice() {
        let rest: Stereo = std::array::from_fn(|channel| {
            mix[channel]
                .iter()
                .zip(&only[channel])
                .map(|(all, part)| all - part)
                .collect()
        });
        stems.push((REST.to_owned(), rest));
    }
    Ok(stems)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Masks that multiply every bin by `factor`, once per stem.
    struct Times(Vec<f32>);

    impl Masker for Times {
        fn masks(&mut self, spectrum: Vec<f32>, _: [usize; 4]) -> Result<Vec<f32>, AnalyzerError> {
            let values = spectrum.len() / 2;
            Ok(self
                .0
                .iter()
                .flat_map(|&factor| (0..values).flat_map(move |_| [factor, 0.0]))
                .collect())
        }
    }

    fn settings(stems: &[&str]) -> Settings {
        Settings {
            stems: stems.iter().map(|&name| name.to_owned()).collect(),
            chunk: 256 * 100,
            n_fft: 1024,
            hop: 256,
            window: 1024,
            zero_dc: false,
        }
    }

    fn mix(length: usize) -> Stereo {
        let wave = |step: f32| (0..length).map(move |n| (n as f32 * step).sin() * 0.3);
        [wave(0.03).collect(), wave(0.071).collect()]
    }

    fn largest(found: &Stereo, wanted: &Stereo, factor: f32) -> f32 {
        found
            .iter()
            .zip(wanted)
            .flat_map(|(a, b)| a.iter().zip(b))
            .map(|(a, b)| (a - b * factor).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn chunks_are_put_together_without_a_seam_or_a_shift() {
        // Longer than two chunks, so that they overlap.
        let mix = mix(2 * 25_600 + 1_234);
        let reported = RefCell::new(Vec::new());

        let found = separate(
            &mut Times(vec![0.25, 0.75]),
            &mix,
            &settings(&["drums", "bass"]),
            &|done| reported.borrow_mut().push(done),
        )
        .unwrap();

        assert_eq!(found.len(), 2);
        for ((name, stem), (wanted, factor)) in found.iter().zip([("drums", 0.25), ("bass", 0.75)])
        {
            assert_eq!(name, wanted);
            assert_eq!(stem[0].len(), mix[0].len());
            let error = largest(stem, &mix, factor);
            assert!(error < 1e-4, "{name}: {error}");
        }
        assert_eq!(reported.borrow().last(), Some(&1.0));
    }

    #[test]
    fn a_model_of_one_stem_also_gives_the_rest() {
        let mix = mix(30_000);

        let found = separate(&mut Times(vec![0.2]), &mix, &settings(&["vocals"]), &|_| {}).unwrap();

        assert_eq!(found[1].0, "other");
        assert!(largest(&found[1].1, &mix, 0.8) < 1e-4);
    }

    #[test]
    fn a_network_of_another_size_is_refused() {
        let two_stems = settings(&["a", "b"]);
        assert!(separate(&mut Times(vec![1.0]), &mix(3_000), &two_stems, &|_| {}).is_err());
    }

    #[test]
    fn the_shipped_settings_can_be_used() {
        let graphs = Path::new(env!("CARGO_MANIFEST_DIR")).join("graphs");
        for model in ["bs4", "sw6", "mel4", "vocals"] {
            let settings = Settings::read(&graphs.join(model)).unwrap();
            for stem in &settings.stems {
                assert!(crate::package::stem_name(stem).is_some(), "{model}: {stem}");
            }
        }
        assert!(Settings::read(&graphs.join("demucs4")).is_err());
    }
}
