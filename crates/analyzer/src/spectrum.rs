//! The transforms around the network of Demucs v4, which the exported graph leaves out. They
//! do what `torch.stft` and `istft` do for `HTDemucs`: centred, reflected edges, periodic
//! Hann window, normalised.

use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::{f32::consts::PI, sync::Arc};

const N_FFT: usize = 4096;
const HOP: usize = 1024;
/// Frequency bins the network sees; the highest one is left out.
pub const BINS: usize = N_FFT / 2;
/// Samples `HTDemucs` adds in front of a segment before the transform.
const PAD: usize = HOP / 2 * 3;

/// Frames the network sees for a signal of `length` samples.
pub fn frames_of(length: usize) -> usize {
    length.div_ceil(HOP)
}

/// The sample at `index` of a signal continued by mirroring at both ends.
fn mirrored(signal: &[f32], index: isize) -> f32 {
    let last = signal.len() as isize - 1;
    let index = if index < 0 {
        -index
    } else if index > last {
        2 * last - index
    } else {
        index
    };
    signal[index as usize]
}

fn reflected(signal: &[f32], left: usize, right: usize) -> Vec<f32> {
    (0..left + signal.len() + right)
        .map(|index| mirrored(signal, index as isize - left as isize))
        .collect()
}

pub struct Transform {
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
}

impl Transform {
    pub fn new() -> Self {
        let mut planner = FftPlanner::new();
        let window = (0..N_FFT)
            .map(|n| 0.5 - 0.5 * (2.0 * PI * n as f32 / N_FFT as f32).cos())
            .collect();
        Self {
            forward: planner.plan_fft_forward(N_FFT),
            inverse: planner.plan_fft_inverse(N_FFT),
            window,
        }
    }

    /// Writes the spectrogram of one channel as real and imaginary parts, each `BINS` rows
    /// of `frames_of(signal.len())` values. The signal has at least `N_FFT` samples.
    pub fn spectrogram(&self, signal: &[f32], real: &mut [f32], imaginary: &mut [f32]) {
        let frames = frames_of(signal.len());
        let padded = reflected(signal, PAD, PAD + frames * HOP - signal.len());
        let centred = reflected(&padded, N_FFT / 2, N_FFT / 2);
        let scale = 1.0 / (N_FFT as f32).sqrt();
        let mut buffer = vec![Complex32::default(); N_FFT];
        // The first two frames of the transform lie in the added edge.
        for frame in 0..frames {
            let start = (frame + 2) * HOP;
            for (n, value) in buffer.iter_mut().enumerate() {
                *value = Complex32::new(centred[start + n] * self.window[n], 0.0);
            }
            self.forward.process(&mut buffer);
            for bin in 0..BINS {
                real[bin * frames + frame] = buffer[bin].re * scale;
                imaginary[bin * frames + frame] = buffer[bin].im * scale;
            }
        }
    }

    /// The signal of `length` samples that belongs to such a spectrogram.
    pub fn signal(&self, real: &[f32], imaginary: &[f32], length: usize) -> Vec<f32> {
        let frames = frames_of(length);
        // Two silent frames on each side, as the transform back expects them.
        let total = frames + 4;
        let size = N_FFT + (total - 1) * HOP;
        let mut sum = vec![0.0f32; size];
        let mut envelope = vec![0.0f32; size];
        let scale = 1.0 / (N_FFT as f32).sqrt();
        let mut buffer = vec![Complex32::default(); N_FFT];
        for position in 0..total {
            buffer.fill(Complex32::default());
            if let Some(frame) = position.checked_sub(2).filter(|&frame| frame < frames) {
                for bin in 0..BINS {
                    let value =
                        Complex32::new(real[bin * frames + frame], imaginary[bin * frames + frame]);
                    buffer[bin] = value;
                    if bin > 0 {
                        buffer[N_FFT - bin] = value.conj();
                    }
                }
            }
            self.inverse.process(&mut buffer);
            let start = position * HOP;
            for n in 0..N_FFT {
                sum[start + n] += buffer[n].re * scale * self.window[n];
                envelope[start + n] += self.window[n] * self.window[n];
            }
        }
        let first = N_FFT / 2 + PAD;
        (first..first + length)
            .map(|index| sum[index] / envelope[index])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tone_comes_back_through_both_transforms() {
        let length = 20_000;
        // Far below the highest bin, which is left out.
        let tone: Vec<f32> = (0..length).map(|n| (n as f32 * 0.07).sin() * 0.5).collect();
        let plane = BINS * frames_of(length);
        let (mut real, mut imaginary) = (vec![0.0; plane], vec![0.0; plane]);
        let transform = Transform::new();

        transform.spectrogram(&tone, &mut real, &mut imaginary);
        let back = transform.signal(&real, &imaginary, length);

        // The ends see mirrored audio; the middle is exact.
        let largest = tone[4_000..16_000]
            .iter()
            .zip(&back[4_000..16_000])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(largest < 1e-4, "{largest}");
    }
}
