//! Pure DSP: `&[f32] -> Analysis`. No knowledge of iced, cpal or app state.

pub mod formants;
pub mod level;
pub mod pitch;
pub mod smoothing;
pub mod spectrum;

/// Result of analysing one window of mono audio.
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// Fundamental frequency; `None` when the frame is unvoiced or silent.
    pub pitch_hz: Option<f32>,
    /// Voicing confidence in 0..=1 (1 - YIN's aperiodicity).
    pub confidence: f32,
    /// Root-mean-square amplitude (linear, full scale = 1.0).
    pub rms: f32,
    /// Relative loudness in dBFS (not calibrated SPL).
    pub level_db: f32,
    /// F1..F3 in Hz; `None` until formant tracking is implemented / frame is not vowel-like.
    pub formants: Option<[f32; 3]>,
    /// Spectral centroid below 5 kHz (voiced frames only); drives the brightness score.
    pub centroid_hz: Option<f32>,
}

impl Default for Analysis {
    /// "Nothing heard": silent, unvoiced (level is floored at -120 dBFS, not 0).
    fn default() -> Self {
        Self {
            pitch_hz: None,
            confidence: 0.0,
            rms: 0.0,
            level_db: level::FLOOR_DB,
            formants: None,
            centroid_hz: None,
        }
    }
}

/// Window length / hop in samples. Tune with benches.
pub const WINDOW: usize = 2048;
pub const HOP: usize = 512;

/// Cuts a stream of arbitrarily sized chunks into overlapping windows: one per `HOP` samples
/// once `WINDOW` samples have arrived. Keeps the frame rate independent of the capture buffer.
#[derive(Debug, Default)]
pub struct Framer {
    window: Vec<f32>,
    since_hop: usize,
}

impl Framer {
    pub fn push(&mut self, mut input: &[f32], mut on_window: impl FnMut(&[f32])) {
        while !input.is_empty() {
            let (head, tail) = input.split_at((HOP - self.since_hop).min(input.len()));
            input = tail;
            self.window.extend_from_slice(head);
            self.since_hop += head.len();
            if self.since_hop == HOP {
                self.since_hop = 0;
                let excess = self.window.len().saturating_sub(WINDOW);
                self.window.drain(..excess);
                if self.window.len() == WINDOW {
                    on_window(&self.window);
                }
            }
        }
    }
}

/// Analyse one window. Silent frames are gated before pitch detection.
pub fn analyze(window: &[f32], sample_rate: f32, cfg: &pitch::PitchConfig) -> Analysis {
    let rms = level::rms(window);
    let level_db = level::dbfs(rms);
    if level_db < level::SILENCE_DB {
        return Analysis {
            rms,
            level_db,
            ..Analysis::default()
        };
    }
    let est = pitch::detect(window, sample_rate, cfg);
    Analysis {
        pitch_hz: est.map(|e| e.hz),
        confidence: est.map_or(0.0, |e| e.confidence),
        rms,
        level_db,
        // Formants are only meaningful on voiced frames.
        centroid_hz: spectrum::centroid(&spectrum::magnitude(window), sample_rate, 5000.0),
        formants: est.and_then(|_| formants::estimate(window, sample_rate)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framer_emits_one_window_per_hop_for_any_chunk_size() {
        let input: Vec<f32> = (0..HOP * 20).map(|i| i as f32).collect();
        for chunk in [100, HOP, 1024, 4096] {
            let mut framer = Framer::default();
            let mut starts = Vec::new();
            for c in input.chunks(chunk) {
                framer.push(c, |w| {
                    assert_eq!(w.len(), WINDOW);
                    starts.push(w[0] as usize);
                });
            }
            let want: Vec<usize> = (0..=20 - WINDOW / HOP).map(|k| k * HOP).collect();
            assert_eq!(starts, want, "chunk {chunk}");
        }
    }
}
