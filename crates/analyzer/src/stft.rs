//! The short-time Fourier transform around the RoFormer networks, which their exported
//! graphs leave out. It does what `torch.stft` and `istft` do there: centred, reflected
//! edges, periodic Hann window as long as the transform, not normalised.

use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::{f32::consts::PI, sync::Arc};

pub struct Stft {
    length: usize,
    hop: usize,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
}

impl Stft {
    pub fn new(length: usize, hop: usize) -> Self {
        let mut planner = FftPlanner::new();
        let window = (0..length)
            .map(|n| 0.5 - 0.5 * (2.0 * PI * n as f32 / length as f32).cos())
            .collect();
        Self {
            length,
            hop,
            forward: planner.plan_fft_forward(length),
            inverse: planner.plan_fft_inverse(length),
            window,
        }
    }

    /// Frequency bins of a spectrum.
    pub fn bins(&self) -> usize {
        self.length / 2 + 1
    }

    /// Frames of the spectrum of `samples` samples.
    pub fn frames_of(&self, samples: usize) -> usize {
        samples / self.hop + 1
    }

    /// Gives `value` every bin of every frame of `signal`, which is longer than half the
    /// transform.
    pub fn forward(&self, signal: &[f32], mut value: impl FnMut(usize, usize, Complex32)) {
        let half = self.length / 2;
        let last = signal.len() as isize - 1;
        // The signal continued by mirroring at both ends.
        let mirrored = |index: isize| {
            let index = index.abs();
            let index = if index > last {
                2 * last - index
            } else {
                index
            };
            signal[index as usize]
        };
        let mut buffer = vec![Complex32::default(); self.length];
        for frame in 0..self.frames_of(signal.len()) {
            let start = (frame * self.hop) as isize - half as isize;
            for (n, sample) in buffer.iter_mut().enumerate() {
                *sample = Complex32::new(mirrored(start + n as isize) * self.window[n], 0.0);
            }
            self.forward.process(&mut buffer);
            for (bin, &found) in buffer.iter().take(self.bins()).enumerate() {
                value(bin, frame, found);
            }
        }
    }

    /// The signal of `hop * (frames - 1)` samples that belongs to a spectrum of `frames`
    /// frames, which `value` gives bin by bin.
    pub fn inverse(&self, frames: usize, value: impl Fn(usize, usize) -> Complex32) -> Vec<f32> {
        let size = self.length + self.hop * frames.saturating_sub(1);
        let mut sum = vec![0.0f32; size];
        let mut envelope = vec![0.0f32; size];
        let scale = 1.0 / self.length as f32;
        let mut buffer = vec![Complex32::default(); self.length];
        for frame in 0..frames {
            for bin in 0..self.bins() {
                let found = value(bin, frame);
                buffer[bin] = found;
                if bin > 0 && bin < self.length - bin {
                    buffer[self.length - bin] = found.conj();
                }
            }
            self.inverse.process(&mut buffer);
            let start = frame * self.hop;
            for n in 0..self.length {
                sum[start + n] += buffer[n].re * scale * self.window[n];
                envelope[start + n] += self.window[n] * self.window[n];
            }
        }
        let first = self.length / 2;
        (first..first + self.hop * frames.saturating_sub(1))
            .map(|index| sum[index] / envelope[index])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signal_comes_back_through_both_transforms() {
        let stft = Stft::new(2048, 441);
        let length = 441 * 40;
        // Every frequency, also the lowest and the highest.
        let signal: Vec<f32> = (0..length)
            .map(|n| ((n * 7919 % 1000) as f32 / 1000.0 - 0.3) * 0.5)
            .collect();
        let frames = stft.frames_of(length);
        let mut spectrum = vec![Complex32::default(); stft.bins() * frames];

        stft.forward(&signal, |bin, frame, value| {
            spectrum[bin * frames + frame] = value;
        });
        let back = stft.inverse(frames, |bin, frame| spectrum[bin * frames + frame]);

        assert_eq!(back.len(), length);
        let largest = signal
            .iter()
            .zip(&back)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(largest < 1e-5, "{largest}");
    }
}
