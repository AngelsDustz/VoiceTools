//! Hz <-> MIDI <-> note name.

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
    fn roundtrip() {
        assert!((midi_to_hz(hz_to_midi(197.0)) - 197.0).abs() < 0.01);
    }
}
