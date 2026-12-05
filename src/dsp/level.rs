//! RMS / dBFS level.

/// Below this, a frame is treated as silence (no pitch/formant analysis).
pub const SILENCE_DB: f32 = -60.0;

/// Lowest reported level.
pub const FLOOR_DB: f32 = -120.0;

pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt()
}

/// Relative level; floors at -120 dB so silence stays finite.
pub fn dbfs(rms: f32) -> f32 {
    (20.0 * rms.max(1e-6).log10()).max(FLOOR_DB)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_scale_sine_is_about_minus_3_db() {
        let x: Vec<f32> = (0..4800)
            .map(|i| (2.0 * std::f32::consts::PI * 100.0 * i as f32 / 48_000.0).sin())
            .collect();
        assert!((dbfs(rms(&x)) + 3.01).abs() < 0.05);
    }

    #[test]
    fn silence_is_floored() {
        assert_eq!(dbfs(rms(&[0.0; 64])), FLOOR_DB);
        assert_eq!(rms(&[]), 0.0);
    }
}
