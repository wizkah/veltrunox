//! Sections of a song and its tempo from what the structure model puts out, as the
//! post-processing of all-in-one does (MIT, see the license beside the graphs).

use super::beats::FPS;

/// What the model can call a section, in the order of its outputs.
pub const LABELS: [&str; 10] = [
    "start", "end", "intro", "outro", "break", "bridge", "inst", "solo", "verse", "chorus",
];
/// A boundary is the highest value this many frames around it.
const NEAR: usize = 48;
/// Its strength is what it has above the mean of this many frames on each side.
const FAR: usize = 1200;

/// A section from `start` to `end` in seconds.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub start: f64,
    pub end: f64,
    pub label: &'static str,
}

fn sigmoid(value: f32) -> f32 {
    1.0 / (1.0 + (-value).exp())
}

/// The largest value at most `reach` from each one.
fn around_largest(values: &[f32], reach: usize) -> impl Iterator<Item = f32> {
    (0..values.len()).map(move |at| {
        let window = &values[at.saturating_sub(reach)..(at + reach + 1).min(values.len())];
        window.iter().copied().fold(f32::NEG_INFINITY, f32::max)
    })
}

/// The frames at which sections change, from the boundary logits.
fn boundaries(logits: &[f32]) -> Vec<usize> {
    let probability: Vec<f32> = logits.iter().map(|&value| sigmoid(value)).collect();
    let peaks: Vec<f32> = probability
        .iter()
        .zip(around_largest(&probability, NEAR))
        .map(|(&value, largest)| if value == largest { value } else { 0.0 })
        .collect();
    // Beyond the ends lies silence.
    let mean = |from: usize, to: usize| -> f64 {
        let to = to.min(peaks.len());
        let from = from.min(to);
        peaks[from..to].iter().map(|&v| f64::from(v)).sum::<f64>() / FAR as f64
    };
    peaks
        .iter()
        .zip(around_largest(&peaks, FAR))
        .enumerate()
        .filter(|&(at, (&value, largest))| {
            value > 0.0
                && value == largest
                && f64::from(value)
                    > (mean(at.saturating_sub(FAR), at) + mean(at + 1, at + 1 + FAR)) / 2.0
        })
        .map(|(at, _)| at)
        .collect()
}

/// The sections of `frames` frames: `section` holds a boundary logit per frame, `function`
/// per label a logit per frame, label by label.
pub fn sections(section: &[f32], function: &[f32]) -> Vec<Section> {
    let frames = section.len();
    if frames == 0 {
        return Vec::new();
    }
    // Per label the sum of its probabilities up to each frame.
    let mut sums = vec![[0.0f64; LABELS.len()]; frames + 1];
    for frame in 0..frames {
        let logits: [f64; LABELS.len()] =
            std::array::from_fn(|label| f64::from(function[label * frames + frame]));
        let largest = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let exponentials = logits.map(|value| (value - largest).exp());
        let total: f64 = exponentials.iter().sum();
        sums[frame + 1] =
            std::array::from_fn(|label| sums[frame][label] + exponentials[label] / total);
    }
    let mut edges = vec![0];
    edges.extend(boundaries(section).into_iter().filter(|&frame| frame > 0));
    edges.push(frames);
    edges
        .windows(2)
        .map(|pair| {
            let (from, to) = (pair[0], pair[1]);
            let mut best = (0, f64::NEG_INFINITY);
            for label in 0..LABELS.len() {
                let sum = sums[to][label] - sums[from][label];
                if sum > best.1 {
                    best = (label, sum);
                }
            }
            Section {
                start: from as f64 / FPS,
                end: to as f64 / FPS,
                label: LABELS[best.0],
            }
        })
        .collect()
}

/// The tempo most beats follow each other with; `None` with fewer than two beats.
pub fn tempo(beats: &[f64]) -> Option<u32> {
    let mut counts = std::collections::BTreeMap::new();
    for pair in beats.windows(2) {
        let bpm = (60.0 / (pair[1] - pair[0])).round_ties_even() as u32;
        *counts.entry(bpm).or_insert(0u32) += 1;
    }
    // Of equally frequent ones the fastest.
    counts
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(bpm, _)| bpm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_change_at_the_peaks_and_are_named_by_their_frames() {
        let frames = 6_000;
        // A probability of nothing: a flat floor would count as peaks everywhere.
        let mut section = vec![-200.0f32; frames];
        section[2_000] = 4.0;
        // A weaker one close by does not count.
        section[2_020] = 3.0;
        section[4_500] = 4.0;
        let mut function = vec![0.0f32; LABELS.len() * frames];
        for (label, from, to) in [(2, 0, 2_000), (8, 2_000, 4_500), (9, 4_500, frames)] {
            function[label * frames + from..label * frames + to].fill(6.0);
        }

        let found = sections(&section, &function);

        let wanted = [
            ("intro", 0.0, 20.0),
            ("verse", 20.0, 45.0),
            ("chorus", 45.0, 60.0),
        ];
        assert_eq!(
            found,
            wanted.map(|(label, start, end)| Section { start, end, label })
        );
    }

    #[test]
    fn nothing_has_no_sections_and_a_flat_recording_one() {
        assert_eq!(sections(&[], &[]), []);
        assert_eq!(sections(&[-200.0; 50], &[0.0; 500]).len(), 1);
    }

    #[test]
    fn the_tempo_is_that_of_most_beats() {
        assert_eq!(tempo(&[0.0, 0.5, 1.0, 1.5, 2.1]), Some(120));
        assert_eq!(tempo(&[1.0]), None);
    }
}
