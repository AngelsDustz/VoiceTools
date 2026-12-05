//! YIN pitch detection (de Cheveigné & Kawahara, 2002) with parabolic refinement.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchConfig {
    pub min_hz: f32,
    pub max_hz: f32,
    /// CMND threshold; lower = stricter voicing. 0.10–0.20 typical.
    pub threshold: f32,
}

impl Default for PitchConfig {
    fn default() -> Self {
        Self {
            min_hz: 60.0,
            max_hz: 1000.0,
            threshold: 0.15,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PitchEstimate {
    pub hz: f32,
    /// 1 - CMND at the chosen lag, clamped to 0..=1.
    pub confidence: f32,
}

/// Returns `None` if unvoiced or if the window is too short for `min_hz`.
pub fn detect(x: &[f32], sample_rate: f32, cfg: &PitchConfig) -> Option<PitchEstimate> {
    let tau_min = ((sample_rate / cfg.max_hz).floor() as usize).max(2);
    let tau_max = (sample_rate / cfg.min_hz).ceil() as usize;
    if x.len() < 2 * tau_max || tau_min >= tau_max {
        return None;
    }
    let w = x.len() - tau_max; // integration window

    // Difference function d(tau), then cumulative-mean-normalised d'(tau).
    let mut cmnd = vec![1.0f32; tau_max + 1];
    let mut running = 0.0f32;
    for tau in 1..=tau_max {
        let d: f32 = (0..w).map(|j| (x[j] - x[j + tau]).powi(2)).sum();
        running += d;
        cmnd[tau] = if running > 0.0 {
            d * tau as f32 / running
        } else {
            1.0
        };
    }

    // First dip below threshold, descending to its local minimum.
    let mut tau = tau_min;
    let found = loop {
        if tau >= tau_max {
            break None;
        }
        if cmnd[tau] < cfg.threshold {
            while tau + 1 < tau_max && cmnd[tau + 1] < cmnd[tau] {
                tau += 1;
            }
            break Some(tau);
        }
        tau += 1;
    }?;

    // Parabolic interpolation around the minimum.
    let (a, b, c) = (cmnd[found - 1], cmnd[found], cmnd[(found + 1).min(tau_max)]);
    let denom = a - 2.0 * b + c;
    let shift = if denom.abs() > 1e-9 {
        0.5 * (a - c) / denom
    } else {
        0.0
    };
    let lag = found as f32 + shift.clamp(-1.0, 1.0);

    Some(PitchEstimate {
        hz: sample_rate / lag,
        confidence: (1.0 - b).clamp(0.0, 1.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const SR: f32 = 48_000.0;

    /// Harmonic stack (1/n amplitudes), so it is not a pure sine.
    fn voice_like(f0: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| {
                (1..=5)
                    .map(|h| (2.0 * PI * f0 * h as f32 * i as f32 / SR).sin() / h as f32)
                    .sum::<f32>()
                    * 0.3
            })
            .collect()
    }

    #[test]
    fn detects_known_f0s_within_one_percent() {
        for f0 in [85.0, 120.0, 165.0, 220.0, 440.0, 800.0] {
            let est = detect(&voice_like(f0, 4096), SR, &PitchConfig::default())
                .unwrap_or_else(|| panic!("no pitch for {f0}"));
            assert!((est.hz - f0).abs() / f0 < 0.01, "f0 {f0} got {}", est.hz);
            assert!(est.confidence > 0.8);
        }
    }

    #[test]
    fn silence_is_unvoiced() {
        assert!(detect(&vec![0.0; 4096], SR, &PitchConfig::default()).is_none());
    }

    #[test]
    fn noise_is_unvoiced() {
        // Deterministic LCG noise.
        let mut s = 12345u32;
        let x: Vec<f32> = (0..4096)
            .map(|_| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s >> 8) as f32 / (1u32 << 24) as f32 - 0.5
            })
            .collect();
        assert!(detect(&x, SR, &PitchConfig::default()).is_none());
    }

    #[test]
    fn too_short_window_is_rejected() {
        assert!(detect(&voice_like(200.0, 512), SR, &PitchConfig::default()).is_none());
    }
}
