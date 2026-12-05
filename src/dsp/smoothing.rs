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

    #[test]
    fn ema_moves_toward_new_value() {
        assert_eq!(ema(None, 10.0, 0.1), 10.0);
        assert!((ema(Some(10.0), 20.0, 0.1) - 11.0).abs() < 1e-6);
    }
}
