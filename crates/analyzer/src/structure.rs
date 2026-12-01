//! The song structure from separated stems (ADR-015, ADR-018): drums, bass, vocals and the
//! rest, their spectrograms, the eight folds of the structure model, and from the mean of
//! what they put out beats, bars and sections.

mod beats;
mod sections;
mod spectrogram;

use crate::audio::{self, MODEL_RATE, Stereo};
use crate::{AnalyzerError, network, weights};
use serde::Deserialize;
use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};
use veltrunox_protocol::{PackageAnalysisDto, PackageSectionDto};

pub const MODEL: &str = "structure";
pub const FOLDS: usize = 8;
const SETTINGS_FILE: &str = "model.json";
/// What the model takes, in its order. The last place is not a name: everything that is
/// not drums, bass or vocals goes there, together.
const PARTS: [Option<&str>; 4] = [Some("bass"), Some("drums"), None, Some("vocals")];
const NAMED: [&str; 3] = ["drums", "bass", "vocals"];

#[derive(Deserialize)]
struct Settings {
    threshold_downbeat: f64,
}

/// What a fold puts out for a recording.
#[derive(Debug, Default, Clone)]
pub struct Logits {
    pub beat: Vec<f32>,
    pub downbeat: Vec<f32>,
    pub section: Vec<f32>,
    /// Per label a value per frame, label by label.
    pub function: Vec<f32>,
}

impl Logits {
    fn parts(&mut self) -> [&mut Vec<f32>; 4] {
        [
            &mut self.beat,
            &mut self.downbeat,
            &mut self.section,
            &mut self.function,
        ]
    }

    /// Adds a share of `other` to the mean of the folds.
    fn add(&mut self, mut other: Self, share: f32) -> Result<(), AnalyzerError> {
        for (sum, found) in self.parts().into_iter().zip(other.parts()) {
            if sum.is_empty() {
                *sum = vec![0.0; found.len()];
            }
            if sum.len() != found.len() {
                return Err(AnalyzerError::Model("the folds do not agree".into()));
            }
            for (sum, value) in sum.iter_mut().zip(found.iter()) {
                *sum += value * share;
            }
        }
        Ok(())
    }
}

/// Beats, bars, sections and tempo from the mean of the folds.
fn found_in(logits: &Logits, threshold_downbeat: f64) -> PackageAnalysisDto {
    let sigmoid = |value: f32| 1.0 / (1.0 + (-value).exp());
    let activations: Vec<[f32; 2]> = logits
        .beat
        .iter()
        .zip(&logits.downbeat)
        .map(|(&beat, &downbeat)| {
            let (beat, downbeat) = (sigmoid(beat), sigmoid(downbeat));
            let nothing = ((1.0 - beat) + (1.0 - downbeat)) / 2.0;
            let only_beat = (beat - downbeat).max(1e-8);
            let sum = only_beat + downbeat + nothing;
            [only_beat / sum, downbeat / sum]
        })
        .collect();
    let tracked = beats::track(&activations, threshold_downbeat);
    let millis = |seconds: f64| (seconds * 1000.0).round() as u64;
    let times: Vec<f64> = tracked.iter().map(|beat| beat.time).collect();
    PackageAnalysisDto {
        bpm: sections::tempo(&times),
        beats_ms: times.iter().map(|&time| millis(time)).collect(),
        downbeats_ms: tracked
            .iter()
            .filter(|beat| beat.position == 1)
            .map(|beat| millis(beat.time))
            .collect(),
        sections: sections::sections(&logits.section, &logits.function)
            .into_iter()
            .map(|section| PackageSectionDto {
                start_ms: millis(section.start),
                end_ms: millis(section.end),
                label: section.label.to_owned(),
            })
            .collect(),
    }
}

/// The stems that make up each part of the model's input.
fn parts_of(stems: &[(String, PathBuf)]) -> Result<[Vec<&Path>; 4], AnalyzerError> {
    let parts = PARTS.map(|part| {
        stems
            .iter()
            .filter(|(name, _)| match part {
                Some(wanted) => name == wanted,
                None => !NAMED.contains(&name.as_str()),
            })
            .map(|(_, path)| path.as_path())
            .collect::<Vec<_>>()
    });
    if parts.iter().any(Vec::is_empty) {
        return Err(AnalyzerError::Usage(
            "the stems drums, bass, vocals and the rest are needed".into(),
        ));
    }
    Ok(parts)
}

/// 16 bit as ffmpeg makes it from floating point.
fn to_16_bit(sample: f32) -> i16 {
    // The conversion saturates.
    (sample * 32_768.0).round_ties_even() as i16
}

/// One channel from two, truncated towards zero as madmom does.
fn mono(signal: &Stereo) -> Vec<i16> {
    signal[0]
        .iter()
        .zip(&signal[1])
        .map(|(&left, &right)| {
            ((i32::from(to_16_bit(left)) + i32::from(to_16_bit(right))) / 2) as i16
        })
        .collect()
}

/// The sum of the stems of one part at the rate of the models.
fn mixed(files: &[&Path]) -> Result<Stereo, AnalyzerError> {
    let mut sum: Stereo = Default::default();
    let mut rate = None;
    for file in files {
        let found = audio::decoded(file)?;
        if rate
            .replace(found.rate)
            .is_some_and(|before| before != found.rate)
        {
            return Err(AnalyzerError::Audio(
                "the stems differ in their rate".into(),
            ));
        }
        for (sum, signal) in sum.iter_mut().zip(&found.signal) {
            sum.resize(sum.len().max(signal.len()), 0.0);
            for (sum, value) in sum.iter_mut().zip(signal) {
                *sum += value;
            }
        }
    }
    let rate = rate.unwrap_or(MODEL_RATE);
    let frames = audio::frames_at(sum[0].len(), rate, MODEL_RATE);
    audio::resampled(&sum, rate, MODEL_RATE, frames)
}

/// `[parts, frames, bands]` of the four parts.
fn spectrograms(
    parts: &[Vec<&Path>; 4],
    report: &dyn Fn(f32),
) -> Result<(Vec<f32>, usize), AnalyzerError> {
    let mut all = Vec::new();
    let mut frames = None;
    for (number, files) in parts.iter().enumerate() {
        let signal = mono(&mixed(files)?);
        let found = spectrogram::frames_of(signal.len());
        if frames.replace(found).is_some_and(|before| before != found) {
            return Err(AnalyzerError::Audio("the stems differ in length".into()));
        }
        all.extend(spectrogram::spectrogram(&signal));
        report((number + 1) as f32 * 0.12 / parts.len() as f32);
    }
    Ok((all, frames.unwrap_or(0)))
}

/// Installs the folds whose weights lie in `installed`, from the graph and the recipes
/// shipped in `shipped`.
fn install(shipped: &Path, installed: &Path) -> Result<Vec<PathBuf>, AnalyzerError> {
    (0..FOLDS)
        .map(|fold| {
            let directory = installed.join(format!("fold{fold}"));
            weights::install_with(shipped, &format!("fold{fold}.json"), &directory)?;
            Ok(directory.join(weights::GRAPH_FILE))
        })
        .collect()
}

/// The structure of the recording that was split into `stems`. `report` is told which
/// fraction is done.
pub fn find(
    stems: &[(String, PathBuf)],
    shipped: &Path,
    installed: &Path,
    report: &dyn Fn(f32),
) -> Result<PackageAnalysisDto, AnalyzerError> {
    let parts = parts_of(stems)?;
    let broken =
        |detail: &dyn std::fmt::Display| AnalyzerError::Model(format!("{SETTINGS_FILE}: {detail}"));
    let file = File::open(shipped.join(SETTINGS_FILE)).map_err(|e| broken(&e))?;
    let settings: Settings =
        serde_json::from_reader(BufReader::new(file)).map_err(|e| broken(&e))?;
    let graphs = install(shipped, installed)?;

    let (input, frames) = spectrograms(&parts, report)?;
    let shape = [1, PARTS.len(), frames, spectrogram::BANDS];
    let mut mean = Logits::default();
    // One fold at a time: each needs gigabytes for a long recording.
    for (done, graph) in graphs.iter().enumerate() {
        report(0.25 + done as f32 * 0.75 / FOLDS as f32);
        let logits = network::structure_fold(graph, input.clone(), shape)?;
        if logits.beat.len() != frames || logits.function.len() != frames * sections::LABELS.len() {
            return Err(AnalyzerError::Model(
                "the network puts out another number of frames".into(),
            ));
        }
        mean.add(logits, 1.0 / FOLDS as f32)?;
    }
    Ok(found_in(&mean, settings.threshold_downbeat))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stems(names: &[&str]) -> Vec<(String, PathBuf)> {
        names
            .iter()
            .map(|&name| (name.to_owned(), PathBuf::from(name)))
            .collect()
    }

    #[test]
    fn what_is_neither_drums_bass_nor_vocals_is_the_rest_together() {
        let files = stems(&["drums", "guitar", "bass", "vocals", "other", "piano"]);

        let parts = parts_of(&files).unwrap();

        assert_eq!(parts[0], [Path::new("bass")]);
        assert_eq!(parts[1], [Path::new("drums")]);
        assert_eq!(parts[2], ["guitar", "other", "piano"].map(Path::new));
        assert_eq!(parts[3], [Path::new("vocals")]);
        assert!(parts_of(&stems(&["vocals", "other"])).is_err());
        assert!(parts_of(&stems(&["drums", "bass", "vocals"])).is_err());
    }

    #[test]
    fn two_channels_become_one_in_16_bit_as_before() {
        let signal: Stereo = [vec![1.5, 3.0 / 32_768.0], vec![1.5, 4.0 / 32_768.0]];
        // Clipped, and halves cut towards zero.
        assert_eq!(mono(&signal), [i16::MAX, 3]);
        let negative: Stereo = [vec![-3.0 / 32_768.0], vec![-4.0 / 32_768.0]];
        assert_eq!(mono(&negative), [-3]);
    }

    #[test]
    fn the_folds_are_averaged() {
        let fold = |value: f32| Logits {
            beat: vec![value],
            downbeat: vec![value],
            section: vec![value],
            function: vec![value; 10],
        };
        let mut mean = Logits::default();
        mean.add(fold(1.0), 0.5).unwrap();
        mean.add(fold(3.0), 0.5).unwrap();
        assert_eq!((mean.beat[0], mean.function[9]), (2.0, 2.0));

        let other = Logits {
            beat: vec![0.0; 2],
            ..fold(0.0)
        };
        assert!(mean.add(other, 0.5).is_err());
    }
}
