//! Windowed magnitude spectrum for the spectrogram view.

use rustfft::{FftPlanner, num_complex::Complex};

/// Hann-windowed magnitude spectrum (first N/2 bins, linear magnitude).
pub fn magnitude(window: &[f32]) -> Vec<f32> {
    let n = window.len();
    if n < 2 {
        return Vec::new();
    }
    let mut buf: Vec<Complex<f32>> = window
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / (n - 1) as f32).cos();
            Complex::new(s * w, 0.0)
        })
        .collect();
    FftPlanner::new().plan_fft_forward(n).process(&mut buf);
    buf[..n / 2].iter().map(|c| c.norm() / n as f32).collect()
}

/// Magnitude-weighted mean frequency below `max_hz`. `mag` is from `magnitude` on an `n`-sample window.
pub fn centroid(mag: &[f32], sample_rate: f32, max_hz: f32) -> Option<f32> {
    let bin_hz = sample_rate / (2 * mag.len()) as f32;
    let (num, den) = mag
        .iter()
        .enumerate()
        .take_while(|(i, _)| (*i as f32 * bin_hz) <= max_hz)
        .fold((0.0f64, 0.0f64), |(n, d), (i, &m)| {
            (n + (i as f32 * bin_hz * m) as f64, d + m as f64)
        });
    (den > 1e-9).then(|| (num / den) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_is_at_sine_bin() {
        let (n, sr, f) = (2048usize, 48_000.0f32, 1500.0f32);
        let x: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * f * i as f32 / sr).sin())
            .collect();
        let m = magnitude(&x);
        let peak = m
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        let hz = peak as f32 * sr / n as f32;
        assert!((hz - f).abs() < sr / n as f32);
    }

    #[test]
    fn centroid_of_sine_is_its_frequency() {
        let (n, sr, f) = (2048usize, 48_000.0f32, 1000.0f32);
        let x: Vec<f32> = (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * f * i as f32 / sr).sin())
            .collect();
        let c = centroid(&magnitude(&x), sr, 5000.0).unwrap();
        assert!((c - f).abs() < 30.0, "{c}");
        assert!(centroid(&magnitude(&vec![0.0; n]), sr, 5000.0).is_none());
    }
}
