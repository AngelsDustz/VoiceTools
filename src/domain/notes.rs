//! Hz <-> MIDI <-> note name, and how pitches are written out.

use serde::{Deserialize, Serialize};

const NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

pub fn hz_to_midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

pub fn midi_to_hz(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

/// Nearest note name (e.g. "A4") and offset in cents (-50..=50).
pub fn describe(hz: f32) -> (String, f32) {
    let m = hz_to_midi(hz);
    let nearest = m.round();
    let idx = (nearest as i32).rem_euclid(12) as usize;
    let octave = (nearest as i32).div_euclid(12) - 1;
    (format!("{}{}", NAMES[idx], octave), (m - nearest) * 100.0)
}

/// Which of the two readings of a pitch comes first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PitchFormat {
    #[default]
    NoteFirst,
    HzFirst,
}

impl PitchFormat {
    pub const ALL: [PitchFormat; 2] = [PitchFormat::NoteFirst, PitchFormat::HzFirst];

    /// Put a note text and an Hz text in (primary, secondary) order.
    pub fn order(self, note: String, hz: String) -> (String, String) {
        match self {
            PitchFormat::NoteFirst => (note, hz),
            PitchFormat::HzFirst => (hz, note),
        }
    }

    /// One-line form: "A3 (220 Hz)" or "220 Hz (A3)".
    pub fn label(self, hz: f32, decimals: usize) -> String {
        let (a, b) = self.order(describe(hz).0, format!("{hz:.decimals$} Hz"));
        format!("{a} ({b})")
    }
}

impl std::fmt::Display for PitchFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            PitchFormat::NoteFirst => "Note (Hz)",
            PitchFormat::HzFirst => "Hz (Note)",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a440_is_a4() {
        let (n, c) = describe(440.0);
        assert_eq!(n, "A4");
        assert!(c.abs() < 0.01);
    }

    #[test]
    fn middle_c_and_cents() {
        assert_eq!(describe(261.63).0, "C4");
        let (n, c) = describe(midi_to_hz(60.0 + 0.3));
        assert_eq!(n, "C4");
        assert!((c - 30.0).abs() < 0.1);
    }

    #[test]
    fn label_follows_the_chosen_order() {
        assert_eq!(PitchFormat::NoteFirst.label(220.0, 0), "A3 (220 Hz)");
        assert_eq!(PitchFormat::HzFirst.label(220.0, 1), "220.0 Hz (A3)");
    }

    #[test]
    fn roundtrip() {
        assert!((midi_to_hz(hz_to_midi(197.0)) - 197.0).abs() < 0.01);
    }
}
