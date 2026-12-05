//! Simplified "brightness" score, 0..=100, from the spectral centroid.
//!
//! Formula: log-frequency position of the centroid between 500 Hz (0) and 2500 Hz (100).
//! A rough, vowel-dependent guide for watching trends within a session; not a clinical measure.

pub const LOW_HZ: f32 = 500.0;
pub const HIGH_HZ: f32 = 2500.0;

pub fn score(centroid_hz: f32) -> f32 {
    let t = (centroid_hz.max(1.0) / LOW_HZ).log2() / (HIGH_HZ / LOW_HZ).log2();
    (t * 100.0).clamp(0.0, 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_and_monotonic() {
        assert_eq!(score(100.0), 0.0);
        assert_eq!(score(LOW_HZ), 0.0);
        assert!((score(HIGH_HZ) - 100.0).abs() < 1e-3);
        assert_eq!(score(9000.0), 100.0);
        assert!(score(900.0) < score(1200.0));
    }
}
