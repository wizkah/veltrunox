//! The spectrogram the structure model takes, 100 frames per second: Hann-windowed magnitude
//! spectrum, triangular filters twelve to the octave, logarithm. It does what madmom's
//! processing chain does (BSD-2-Clause, see the license beside the graphs).

use rustfft::{FftPlanner, num_complex::Complex32};
use std::f64::consts::PI;

const FRAME: usize = 2048;
/// Samples between two frames: 100 frames per second at 44.1 kHz.
pub const HOP: usize = 441;
const BINS: usize = FRAME / 2;
/// Bands of the filterbank.
pub const BANDS: usize = 81;
const BANDS_PER_OCTAVE: f64 = 12.0;
const LOWEST: f64 = 30.0;
const HIGHEST: f64 = 17_000.0;
const REFERENCE: f64 = 440.0;
const RATE: f64 = 44_100.0;

pub fn frames_of(samples: usize) -> usize {
    samples.div_ceil(HOP)
}

/// One band: its weights from the bin `first` on.
struct Band {
    first: usize,
    weights: Vec<f32>,
}

/// The bin nearest to a frequency; never the first one.
fn nearest_bin(frequency: f64) -> usize {
    let width = RATE / FRAME as f64;
    let above = ((frequency / width).ceil() as usize).clamp(1, BINS - 1);
    let below = above - 1;
    if frequency - (below as f64) * width < (above as f64) * width - frequency {
        below
    } else {
        above
    }
}

fn filterbank() -> Vec<Band> {
    let step = |frequency: f64| (frequency / REFERENCE).log2() * BANDS_PER_OCTAVE;
    let (low, high) = (step(LOWEST).floor() as i32, step(HIGHEST).ceil() as i32);
    let mut bins: Vec<usize> = (low..high)
        .map(|n| REFERENCE * 2f64.powf(f64::from(n) / BANDS_PER_OCTAVE))
        .filter(|frequency| (LOWEST..=HIGHEST).contains(frequency))
        .map(nearest_bin)
        .collect();
    bins.dedup();
    bins.windows(3)
        .map(|corners| {
            let (start, mut centre, mut stop) = (corners[0], corners[1], corners[2]);
            if stop - start < 2 {
                (centre, stop) = (start, start + 1);
            }
            let (rising, falling) = (centre - start, stop - centre);
            let weights: Vec<f32> = (0..rising)
                .map(|n| n as f64 / rising as f64)
                .chain((0..falling).map(|n| 1.0 - n as f64 / falling as f64))
                .map(|weight| weight as f32)
                .collect();
            let sum: f32 = weights.iter().sum();
            Band {
                first: start,
                weights: weights.iter().map(|weight| weight / sum).collect(),
            }
        })
        .collect()
}

/// Of a mono signal in 16 bit: `frames_of(signal.len())` rows of `BANDS` values.
pub fn spectrogram(signal: &[i16]) -> Vec<f32> {
    let bands = filterbank();
    let window: Vec<f64> = (0..FRAME)
        .map(|n| 0.5 - 0.5 * (2.0 * PI * n as f64 / (FRAME - 1) as f64).cos())
        .map(|value| value / f64::from(i16::MAX))
        .collect();
    let transform = FftPlanner::<f32>::new().plan_fft_forward(FRAME);
    let mut buffer = vec![Complex32::default(); FRAME];
    let mut magnitudes = vec![0.0f32; BINS];
    let mut found = Vec::with_capacity(frames_of(signal.len()) * BANDS);
    for frame in 0..frames_of(signal.len()) {
        // Frame `n` lies around sample `n * HOP`; beyond the signal is silence.
        let start = (frame * HOP) as isize - (FRAME / 2) as isize;
        for (n, value) in buffer.iter_mut().enumerate() {
            let sample = usize::try_from(start + n as isize)
                .ok()
                .and_then(|at| signal.get(at))
                .copied()
                .unwrap_or_default();
            *value = Complex32::new((f64::from(sample) * window[n]) as f32, 0.0);
        }
        transform.process(&mut buffer);
        for (magnitude, value) in magnitudes.iter_mut().zip(&buffer) {
            *magnitude = value.norm();
        }
        found.extend(bands.iter().map(|band| {
            let sum: f32 = band
                .weights
                .iter()
                .zip(&magnitudes[band.first..])
                .map(|(weight, magnitude)| weight * magnitude)
                .sum();
            (sum + 1.0).log10()
        }));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filterbank_has_the_bands_of_the_model() {
        let bands = filterbank();
        assert_eq!(bands.len(), BANDS);
        for band in &bands {
            let sum: f32 = band.weights.iter().sum();
            assert!((sum - 1.0).abs() < 1e-5, "{sum}");
            assert!(band.first + band.weights.len() <= BINS);
        }
    }

    #[test]
    fn a_tone_shows_in_its_band_and_silence_nowhere() {
        let tone: Vec<i16> = (0..44_100)
            .map(|n| ((2.0 * PI * 440.0 * n as f64 / RATE).sin() * 16_000.0) as i16)
            .collect();

        let found = spectrogram(&tone);
        let silent = spectrogram(&[0; 1_000]);

        assert_eq!(found.len(), 100 * BANDS);
        let middle = &found[50 * BANDS..51 * BANDS];
        let loudest = middle.iter().copied().fold(0.0, f32::max);
        let band = middle.iter().position(|&value| value == loudest).unwrap();
        let centre = filterbank()[band].first as f64 * RATE / FRAME as f64;
        assert!((centre - 440.0).abs() < 50.0, "{centre}");
        assert_eq!(silent, vec![0.0; 3 * BANDS]);
    }
}
