//! Demucs v4 for a whole recording: normalisation, one fixed shift and segments overlapping
//! by a quarter, as `demucs-infer` does with the original weights.

use crate::AnalyzerError;
use crate::audio::{CHANNELS, Stereo};
use veltrunox_core::SplitModel;

/// Samples of one segment: 7.8 s at 44.1 kHz.
pub const SEGMENT: usize = 343_980;
/// The sources of the six-stem model in the order of its outputs; four stems are the first four.
const SOURCES: [&str; 6] = ["drums", "bass", "other", "vocals", "guitar", "piano"];
const MAX_SHIFT: usize = 22_050;
/// What `random.randint(0, MAX_SHIFT)` of CPython gives after `random.seed(0)`: the same
/// input shall give the same stems, and the same as before.
const SHIFT: usize = 12_623;
const STRIDE: usize = SEGMENT * 3 / 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    FourStems,
    SixStems,
}

impl Model {
    /// `None` if it is not a model of Demucs.
    pub fn of(model: SplitModel) -> Option<Self> {
        match model {
            SplitModel::DemucsFour => Some(Self::FourStems),
            SplitModel::DemucsSix => Some(Self::SixStems),
            _ => None,
        }
    }

    pub fn sources(self) -> &'static [&'static str] {
        match self {
            Self::FourStems => &SOURCES[..4],
            Self::SixStems => &SOURCES,
        }
    }
}

/// One segment of `SEGMENT` samples in, one segment per source out.
pub trait Segmenter {
    fn separate(&mut self, segment: &Stereo) -> Result<Vec<Stereo>, AnalyzerError>;
}

/// Mean and standard deviation (with `n - 1`, as `torch.std`).
pub fn spread<'a>(values: impl Iterator<Item = &'a f32> + Clone) -> (f32, f32) {
    let (count, sum) = values.clone().fold((0u64, 0.0f64), |(count, sum), &v| {
        (count + 1, sum + f64::from(v))
    });
    let mean = sum / count as f64;
    let squares: f64 = values.map(|&v| (f64::from(v) - mean).powi(2)).sum();
    (
        mean as f32,
        (squares / (count.max(2) - 1) as f64).sqrt() as f32,
    )
}

/// Rises to the middle of a segment and falls again, at most 1.
fn weights() -> Vec<f32> {
    let rising = 1..=SEGMENT / 2;
    let falling = (1..=SEGMENT - SEGMENT / 2).rev();
    let peak = (SEGMENT - SEGMENT / 2) as f32;
    rising.chain(falling).map(|n| n as f32 / peak).collect()
}

/// `SEGMENT` samples from `start`: what `base` has there, silence elsewhere.
fn around(base: &[f32], start: isize) -> Vec<f32> {
    (start..start + SEGMENT as isize)
        .map(|index| {
            usize::try_from(index)
                .ok()
                .and_then(|i| base.get(i))
                .copied()
        })
        .map(Option::unwrap_or_default)
        .collect()
}

/// The sources of `length` samples starting at `first` in `base`, segment by segment.
fn in_segments(
    segmenter: &mut dyn Segmenter,
    base: &Stereo,
    first: usize,
    length: usize,
    sources: usize,
    report: &dyn Fn(f32),
) -> Result<Vec<Stereo>, AnalyzerError> {
    let weight = weights();
    let silent = || -> Stereo { std::array::from_fn(|_| vec![0.0; length]) };
    let mut total: Vec<Stereo> = (0..sources).map(|_| silent()).collect();
    let mut sum_weight = vec![0.0f32; length];
    for offset in (0..length).step_by(STRIDE) {
        let chunk = SEGMENT.min(length - offset);
        let trim = (SEGMENT - chunk) / 2;
        let start = (first + offset) as isize - trim as isize;
        let input: Stereo = std::array::from_fn(|channel| around(&base[channel], start));
        let separated = segmenter.separate(&input)?;
        for (sum, found) in total.iter_mut().zip(&separated) {
            for channel in 0..CHANNELS {
                let target = &mut sum[channel][offset..offset + chunk];
                let source = &found[channel][trim..trim + chunk];
                for ((sum, value), weight) in target.iter_mut().zip(source).zip(&weight) {
                    *sum += weight * value;
                }
            }
        }
        for (sum, weight) in sum_weight[offset..offset + chunk].iter_mut().zip(&weight) {
            *sum += weight;
        }
        report((offset + chunk) as f32 / length as f32);
    }
    for signal in total.iter_mut().flatten() {
        for (sample, weight) in signal.iter_mut().zip(&sum_weight) {
            *sample /= weight;
        }
    }
    Ok(total)
}

/// Splits `mix` (44.1 kHz) into the sources of the model, each as long as the mix. `report`
/// is told which fraction is done.
pub fn separate(
    segmenter: &mut dyn Segmenter,
    mix: &Stereo,
    model: Model,
    report: &dyn Fn(f32),
) -> Result<Vec<Stereo>, AnalyzerError> {
    let length = mix[0].len();
    let level: Vec<f32> = mix[0]
        .iter()
        .zip(&mix[1])
        .map(|(l, r)| (l + r) / 2.0)
        .collect();
    let (mean, deviation) = spread(level.iter());
    let deviation = deviation + 1e-8;
    let base: Stereo = std::array::from_fn(|channel| {
        let silence = std::iter::repeat_n(0.0, MAX_SHIFT);
        let normalised = mix[channel].iter().map(|v| (v - mean) / deviation);
        silence.clone().chain(normalised).chain(silence).collect()
    });
    let shifted_length = length + MAX_SHIFT - SHIFT;
    let sources = model.sources().len();
    let mut separated = in_segments(segmenter, &base, SHIFT, shifted_length, sources, report)?;
    for signal in separated.iter_mut().flatten() {
        signal.drain(..MAX_SHIFT - SHIFT);
        signal.iter_mut().for_each(|v| *v = *v * deviation + mean);
    }
    Ok(separated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Gives every source the segment it was given.
    struct Same(usize);

    impl Segmenter for Same {
        fn separate(&mut self, segment: &Stereo) -> Result<Vec<Stereo>, AnalyzerError> {
            Ok((0..self.0).map(|_| segment.clone()).collect())
        }
    }

    #[test]
    fn segments_are_put_together_without_a_seam_or_a_shift() {
        // Longer than two segments, so that they overlap.
        let length = 2 * SEGMENT + 12_345;
        let wave = |step: f32| (0..length).map(move |n| (n as f32 * step).sin() * 0.3);
        let mix: Stereo = [wave(0.01).collect(), wave(0.017).collect()];
        let reported = RefCell::new(Vec::new());

        let found = separate(&mut Same(4), &mix, Model::FourStems, &|done| {
            reported.borrow_mut().push(done);
        })
        .unwrap();

        assert_eq!(found.len(), 4);
        for source in &found {
            for (got, wanted) in source.iter().zip(&mix) {
                assert_eq!(got.len(), length);
                let largest = got
                    .iter()
                    .zip(wanted)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0, f32::max);
                assert!(largest < 1e-5, "{largest}");
            }
        }
        assert_eq!(reported.borrow().last(), Some(&1.0));
    }

    #[test]
    fn only_the_models_of_demucs_are_known() {
        let six = Model::of(SplitModel::DemucsSix);
        assert_eq!(six, Some(Model::SixStems));
        assert_eq!(Model::SixStems.sources().len(), 6);
        assert_eq!(Model::of(SplitModel::RoformerFour), None);
    }
}
