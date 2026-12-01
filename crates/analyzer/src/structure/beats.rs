//! Beats and downbeats from the activations of the structure model: the dynamic Bayesian
//! network of madmom's `DBNDownBeatTrackingProcessor` with bars of three and four beats,
//! decoded with the Viterbi algorithm (BSD-2-Clause, see the license beside the graphs).

/// Frames per second of the activations.
pub const FPS: f64 = 100.0;
const SLOWEST_BPM: f64 = 55.0;
const FASTEST_BPM: f64 = 215.0;
const TEMPI: usize = 60;
/// How unwilling the tempo is to change from one beat to the next.
const TRANSITION_LAMBDA: f64 = 100.0;
/// The part of a beat, one in this many, in which a beat is expected to be heard.
const OBSERVATION_LAMBDA: u8 = 16;
const BEATS_PER_BAR: [usize; 2] = [3, 4];

/// A beat in seconds with its position in the bar, 1 being the downbeat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beat {
    pub time: f64,
    pub position: usize,
}

/// The lengths of a beat in frames: `TEMPI` of them, evenly in the logarithm.
fn intervals() -> Vec<usize> {
    let (shortest, longest) = (60.0 * FPS / FASTEST_BPM, 60.0 * FPS / SLOWEST_BPM);
    let all = (longest.round_ties_even() - shortest.round_ties_even()) as usize + 1;
    if TEMPI >= all {
        return (0..all)
            .map(|n| shortest.round_ties_even() as usize + n)
            .collect();
    }
    let (low, high) = (shortest.log2(), longest.log2());
    (TEMPI..)
        .map(|count| {
            let mut found: Vec<usize> = (0..count)
                .map(|n| low + (high - low) * n as f64 / (count - 1) as f64)
                .map(|exponent| exponent.exp2().round_ties_even() as usize)
                .collect();
            found.dedup();
            found
        })
        .find(|found| found.len() >= TEMPI)
        .unwrap_or_default()
}

/// What a state expects to be heard.
const NOTHING: u8 = 0;
const BEAT: u8 = 1;
const DOWNBEAT: u8 = 2;

/// The states of one bar length: beat by beat, within a beat one chain of states per tempo,
/// one state per frame of the beat.
struct Bar {
    /// Per state what it expects.
    expects: Vec<u8>,
    /// Per state its position in the bar, from 1.
    position: Vec<usize>,
    /// The first states of the chains, with the beat they start and the tempo.
    starts: Vec<(usize, usize, usize)>,
    /// The last state of the chain of `[beat][tempo]`.
    ends: Vec<Vec<usize>>,
    /// The logarithm of the probability to go from the tempo `[from]` to `[to]`.
    change: Vec<Vec<f64>>,
}

/// From each tempo to each other one at the start of a beat; minus infinity if impossible.
fn tempo_changes(intervals: &[usize]) -> Vec<Vec<f64>> {
    intervals
        .iter()
        .map(|&from| {
            let found: Vec<f64> = intervals
                .iter()
                .map(|&to| {
                    let ratio = to as f64 / from as f64;
                    let probability = (-TRANSITION_LAMBDA * (ratio - 1.0).abs()).exp();
                    if probability <= f64::EPSILON {
                        0.0
                    } else {
                        probability
                    }
                })
                .collect();
            let sum: f64 = found.iter().sum();
            found
                .iter()
                .map(|probability| (probability / sum).ln())
                .collect()
        })
        .collect()
}

impl Bar {
    fn new(beats: usize, intervals: &[usize]) -> Self {
        let mut bar = Self {
            expects: Vec::new(),
            position: Vec::new(),
            starts: Vec::new(),
            ends: Vec::new(),
            change: tempo_changes(intervals),
        };
        let border = 1.0 / f64::from(OBSERVATION_LAMBDA);
        for beat in 0..beats {
            let mut ends = Vec::new();
            for (tempo, &interval) in intervals.iter().enumerate() {
                bar.starts.push((bar.expects.len(), beat, tempo));
                for step in 0..interval {
                    let expects = match (step as f64 / interval as f64) < border {
                        false => NOTHING,
                        true if beat == 0 => DOWNBEAT,
                        true => BEAT,
                    };
                    bar.expects.push(expects);
                    bar.position.push(beat + 1);
                }
                ends.push(bar.expects.len() - 1);
            }
            bar.ends.push(ends);
        }
        bar
    }

    /// The most probable states, one per frame, and the logarithm of their probability.
    /// `densities` holds per frame the logarithm of what each kind of state makes of it.
    fn decoded(&self, densities: &[[f64; 3]]) -> (Vec<usize>, f64) {
        let states = self.expects.len();
        let beats = self.ends.len();
        let starts = self.starts.len();
        let mut previous = vec![(1.0 / states as f64).ln(); states];
        let mut current = vec![0.0f64; states];
        // Only the first state of a chain has a choice where it comes from.
        let mut came_from = vec![0u32; densities.len() * starts];
        for (density, came_from) in densities.iter().zip(came_from.chunks_exact_mut(starts)) {
            // Within a chain: the state before.
            for state in 1..states {
                current[state] = previous[state - 1] + density[usize::from(self.expects[state])];
            }
            for (&(state, beat, tempo), came_from) in self.starts.iter().zip(came_from) {
                let ends = &self.ends[(beat + beats - 1) % beats];
                let mut best = f64::NEG_INFINITY;
                for (from, &end) in ends.iter().enumerate() {
                    let change = self.change[from][tempo];
                    if change > f64::NEG_INFINITY && previous[end] + change > best {
                        best = previous[end] + change;
                        *came_from = end as u32;
                    }
                }
                current[state] = best + density[usize::from(self.expects[state])];
            }
            std::mem::swap(&mut previous, &mut current);
        }
        let (mut state, mut probability) = (0, f64::NEG_INFINITY);
        for (candidate, &value) in previous.iter().enumerate() {
            if value > probability {
                (state, probability) = (candidate, value);
            }
        }
        let mut start_of = vec![None; states];
        for (index, &(first, ..)) in self.starts.iter().enumerate() {
            start_of[first] = Some(index);
        }
        let mut path = vec![0; densities.len()];
        for frame in (0..densities.len()).rev() {
            path[frame] = state;
            state = match start_of[state] {
                Some(index) => came_from[frame * starts + index] as usize,
                None => state - 1,
            };
        }
        (path, probability)
    }
}

/// The beats of a recording from `[beat but not downbeat, downbeat]` per frame; frames
/// before the first and after the last one with an activation of `threshold` are left out.
pub fn track(activations: &[[f32; 2]], threshold: f64) -> Vec<Beat> {
    let loud = |frame: &[f32; 2]| frame.iter().any(|&value| f64::from(value) >= threshold);
    let (Some(first), Some(last)) = (
        activations.iter().position(loud),
        activations.iter().rposition(loud),
    ) else {
        return Vec::new();
    };
    let heard = &activations[first..=last];
    let densities: Vec<[f64; 3]> = heard
        .iter()
        .map(|&[beat, downbeat]| {
            let nothing = (1.0 - (beat + downbeat)) / f32::from(OBSERVATION_LAMBDA - 1);
            [nothing, beat, downbeat].map(|value| f64::from(value.ln()))
        })
        .collect();
    let intervals = intervals();
    let mut best: Option<(Bar, Vec<usize>, f64)> = None;
    for beats in BEATS_PER_BAR {
        let bar = Bar::new(beats, &intervals);
        let (path, probability) = bar.decoded(&densities);
        if best.as_ref().is_none_or(|found| probability > found.2) {
            best = Some((bar, path, probability));
        }
    }
    let Some((bar, path, _)) = best else {
        return Vec::new();
    };
    // A beat lies at the strongest activation of the frames in which one is expected.
    let mut found = Vec::new();
    let mut start = None;
    for frame in 0..=path.len() {
        let expected = path
            .get(frame)
            .is_some_and(|&state| bar.expects[state] != NOTHING);
        match (start, expected) {
            (None, true) => start = Some(frame),
            (Some(from), false) => {
                let mut peak = (from, f32::NEG_INFINITY);
                for (at, values) in heard.iter().enumerate().take(frame).skip(from) {
                    for &value in values {
                        if value > peak.1 {
                            peak = (at, value);
                        }
                    }
                }
                found.push(Beat {
                    time: (peak.0 + first) as f64 / FPS,
                    position: bar.position[path[peak.0]],
                });
                start = None;
            }
            _ => {}
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixty_tempi_are_spread_over_the_range() {
        let found = intervals();
        assert_eq!(found.len(), 60);
        assert_eq!((found[0], found[59]), (28, 109));
        assert!(found.windows(2).all(|pair| pair[0] < pair[1]));
    }

    /// Activations with a beat every `interval` frames, every `per_bar`th one a downbeat.
    fn clicks(interval: usize, per_bar: usize, frames: usize) -> Vec<[f32; 2]> {
        (0..frames)
            .map(|frame| match frame.checked_sub(100) {
                Some(since) if since % interval == 0 => {
                    if (since / interval).is_multiple_of(per_bar) {
                        [0.02, 0.9]
                    } else {
                        [0.9, 0.02]
                    }
                }
                _ => [0.001, 0.001],
            })
            .collect()
    }

    #[test]
    fn beats_and_bars_are_found_where_they_are_heard() {
        for per_bar in [3, 4] {
            let found = track(&clicks(50, per_bar, 100 + 50 * 24 - 40), 0.24);

            assert_eq!(found.len(), 24, "{per_bar}: {found:?}");
            for (number, beat) in found.iter().enumerate() {
                assert!((beat.time - (1.0 + number as f64 * 0.5)).abs() < 1e-9);
                assert_eq!(beat.position, number % per_bar + 1);
            }
        }
    }

    #[test]
    fn silence_has_no_beats() {
        assert_eq!(track(&[[0.001, 0.001]; 500], 0.24), []);
        assert_eq!(track(&[], 0.24), []);
    }
}
