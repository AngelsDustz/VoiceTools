//! Small smoothing helpers for noisy per-frame estimates.

/// Median of the values (mean of the middle two for even counts). `None` when empty.
pub fn median(values: &[f32]) -> Option<f32> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_by(f32::total_cmp);
    let m = v.len() / 2;
    Some(if v.len() % 2 == 1 {
        v[m]
    } else {
        (v[m - 1] + v[m]) / 2.0
    })
}

/// Per-formant median over the most recent `n` frames.
pub fn median_formants(history: &[[f32; 3]], n: usize) -> Option<[f32; 3]> {
    let recent = &history[history.len().saturating_sub(n)..];
    let mut out = [0.0; 3];
    for (i, o) in out.iter_mut().enumerate() {
        *o = median(&recent.iter().map(|f| f[i]).collect::<Vec<_>>())?;
    }
    Some(out)
}

/// Exponential moving average step; `alpha` is the weight of the new sample.
pub fn ema(prev: Option<f32>, new: f32, alpha: f32) -> f32 {
    prev.map_or(new, |p| p + alpha * (new - p))
}

/// Frames that must agree before a new pitch is shown after silence (~30 ms).
const ONSET_FRAMES: usize = 3;
/// Frames that must agree before a large jump is believed (~40 ms).
const JUMP_FRAMES: usize = 4;
/// Dropouts and outliers up to this long keep the last value (~30 ms).
const HOLD_FRAMES: usize = 3;
/// Median window over accepted values.
const PITCH_MEDIAN_N: usize = 5;
/// Frame-to-frame change beyond this is treated as a jump, not a glide.
const MAX_JUMP_SEMITONES: f32 = 4.0;

/// Cleans the raw per-frame pitch: rejects onset blips and octave errors, bridges very short
/// dropouts and median-smooths the rest.
#[derive(Debug, Clone, Default)]
pub struct PitchTracker {
    /// Recent trusted values; empty while there is no pitch.
    accepted: Vec<f32>,
    /// Consecutive, mutually consistent values not yet trusted.
    pending: Vec<f32>,
    /// Frames since the last trusted value.
    stale: usize,
}

fn near(a: f32, b: f32) -> bool {
    (12.0 * (a / b).log2()).abs() <= MAX_JUMP_SEMITONES
}

impl PitchTracker {
    pub fn push(&mut self, raw: Option<f32>) -> Option<f32> {
        let current = median(&self.accepted);
        match raw {
            Some(hz) if current.is_some_and(|c| near(hz, c)) => {
                self.pending.clear();
                self.accepted.push(hz);
                if self.accepted.len() > PITCH_MEDIAN_N {
                    self.accepted.remove(0);
                }
                self.stale = 0;
            }
            Some(hz) => {
                if self.pending.last().is_some_and(|&p| !near(hz, p)) {
                    self.pending.clear();
                }
                self.pending.push(hz);
                self.stale += 1;
                let needed = if current.is_some() {
                    JUMP_FRAMES
                } else {
                    ONSET_FRAMES
                };
                if self.pending.len() >= needed {
                    self.accepted = std::mem::take(&mut self.pending);
                    self.stale = 0;
                }
            }
            None => {
                self.pending.clear();
                self.stale += 1;
            }
        }
        if self.stale > HOLD_FRAMES {
            self.accepted.clear();
        }
        median(&self.accepted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_rejects_outliers() {
        assert_eq!(median(&[300.0, 310.0, 900.0, 305.0, 295.0]), Some(305.0));
        assert_eq!(median(&[1.0, 3.0]), Some(2.0));
        assert_eq!(median(&[]), None);
    }

    #[test]
    fn formant_median_uses_only_recent_frames() {
        let h = [
            [1000.0, 1.0, 1.0],
            [700.0, 2.0, 2.0],
            [710.0, 2.0, 2.0],
            [705.0, 2.0, 2.0],
        ];
        assert_eq!(median_formants(&h, 3).unwrap()[0], 705.0);
        assert!(median_formants(&[], 3).is_none());
    }

    fn track(raw: &[Option<f32>]) -> Vec<Option<f32>> {
        let mut t = PitchTracker::default();
        raw.iter().map(|&hz| t.push(hz)).collect()
    }

    /// A tracker input that has already locked onto 200 Hz, followed by `tail`.
    fn locked_then(tail: &[Option<f32>]) -> Vec<Option<f32>> {
        let mut raw = vec![Some(200.0); 5];
        raw.extend_from_slice(tail);
        track(&raw).split_off(5)
    }

    #[test]
    fn onset_needs_agreeing_frames_so_blips_are_dropped() {
        assert_eq!(track(&[Some(65.0), None, None]), vec![None; 3]);
        assert_eq!(
            track(&[Some(65.0), Some(200.0), Some(201.0), Some(199.0)]),
            vec![None, None, None, Some(200.0)]
        );
    }

    #[test]
    fn spikes_and_octave_blips_are_rejected() {
        let out = locked_then(&[Some(100.0), Some(400.0), Some(65.0), Some(200.0)]);
        assert_eq!(out, vec![Some(200.0); 4]);
    }

    #[test]
    fn sustained_jump_is_accepted() {
        let out = locked_then(&[Some(300.0); 4]);
        assert_eq!(out[..3], [Some(200.0); 3]);
        assert_eq!(out[3], Some(300.0));
    }

    #[test]
    fn short_dropout_is_held_and_long_one_is_a_gap() {
        let out = locked_then(&[None; 5]);
        assert_eq!(out[..3], [Some(200.0); 3]);
        assert_eq!(out[3..], [None; 2]);
    }

    #[test]
    fn inconsistent_noise_does_not_hold_a_stale_value() {
        let out = locked_then(&[Some(65.0), Some(900.0), Some(65.0), Some(900.0)]);
        assert_eq!(out[3], None);
    }

    #[test]
    fn glide_is_followed() {
        let raw: Vec<_> = (0..40).map(|i| Some(150.0 + 3.0 * i as f32)).collect();
        assert!(track(&raw)[2..].iter().all(Option::is_some));
        assert_eq!(track(&raw)[39], Some(261.0));
    }

    #[test]
    fn ema_moves_toward_new_value() {
        assert_eq!(ema(None, 10.0, 0.1), 10.0);
        assert!((ema(Some(10.0), 20.0, 0.1) - 11.0).abs() < 1e-6);
    }
}
