//! LPC formant estimation (F1..F3).
//!
//! Pipeline: low-pass + decimate to ~11-12 kHz -> pre-emphasis -> Hann window ->
//! autocorrelation -> Levinson-Durbin -> polynomial roots -> keep resonant roots
//! (narrow bandwidth, above `MIN_FORMANT_HZ`) -> lowest three.
//!
//! Only meaningful on voiced, vowel-like frames; `analyze` gates on voicing.

use rustfft::num_complex::Complex;
use std::f64::consts::PI;

/// Target rate after decimation. LPC order scales with it (~1 pole pair per kHz + 2).
const TARGET_RATE: f64 = 11_000.0;
const PRE_EMPHASIS: f64 = 0.97;
/// Roots below this are glottal/DC artefacts, not formants.
const MIN_FORMANT_HZ: f64 = 90.0;
/// Wide-bandwidth roots are spectral tilt, not resonances.
const MAX_BANDWIDTH_HZ: f64 = 500.0;

pub fn estimate(window: &[f32], sample_rate: f32) -> Option<[f32; 3]> {
    let sr = sample_rate as f64;
    let factor = ((sr / TARGET_RATE).floor() as usize).max(1);
    let sr_ds = sr / factor as f64;
    let x = decimate(window, factor);
    if x.len() < 64 {
        return None;
    }

    // Pre-emphasis then Hann window.
    let n = x.len();
    let mut y = vec![0.0f64; n];
    for i in 1..n {
        y[i] = x[i] - PRE_EMPHASIS * x[i - 1];
    }
    for (i, v) in y.iter_mut().enumerate() {
        *v *= 0.5 - 0.5 * (2.0 * PI * i as f64 / (n - 1) as f64).cos();
    }

    let order = 2 + (sr_ds / 1000.0).round() as usize;
    let r: Vec<f64> = (0..=order)
        .map(|k| (k..n).map(|i| y[i] * y[i - k]).sum())
        .collect();
    let a = levinson(&r, order)?;

    let mut formants: Vec<(f64, f64)> = poly_roots(&a)
        .into_iter()
        .filter(|z| z.im > 0.0 && z.norm() > 0.0)
        .map(|z| {
            let hz = z.im.atan2(z.re) * sr_ds / (2.0 * PI);
            let bw = -z.norm().ln() * sr_ds / PI;
            (hz, bw)
        })
        .filter(|&(hz, bw)| {
            hz > MIN_FORMANT_HZ && hz < sr_ds / 2.0 - 100.0 && bw < MAX_BANDWIDTH_HZ
        })
        .collect();
    formants.sort_by(|p, q| p.0.total_cmp(&q.0));
    (formants.len() >= 3).then(|| {
        [
            formants[0].0 as f32,
            formants[1].0 as f32,
            formants[2].0 as f32,
        ]
    })
}

/// Windowed-sinc low-pass (Hamming) fused with decimation.
fn decimate(x: &[f32], factor: usize) -> Vec<f64> {
    if factor == 1 {
        return x.iter().map(|&s| s as f64).collect();
    }
    let half = 4 * factor;
    let fc = 0.45 / factor as f64; // cycles/sample at the input rate
    let taps: Vec<f64> = (0..=2 * half)
        .map(|i| {
            let m = i as f64 - half as f64;
            let sinc = if m == 0.0 {
                2.0 * fc
            } else {
                (2.0 * PI * fc * m).sin() / (PI * m)
            };
            sinc * (0.54 - 0.46 * (2.0 * PI * i as f64 / (2 * half) as f64).cos())
        })
        .collect();
    (half..x.len().saturating_sub(half))
        .step_by(factor)
        .map(|c| {
            taps.iter()
                .enumerate()
                .map(|(i, t)| t * x[c + i - half] as f64)
                .sum()
        })
        .collect()
}

/// Returns `[1, a1, .., ap]` (A(z) = 1 + sum a_k z^-k), or `None` for silent input.
fn levinson(r: &[f64], order: usize) -> Option<Vec<f64>> {
    if r[0] <= 1e-12 {
        return None;
    }
    let mut a = vec![0.0f64; order + 1];
    a[0] = 1.0;
    let mut err = r[0] * (1.0 + 1e-9); // tiny white-noise correction for stability
    for i in 1..=order {
        let acc: f64 = (0..i).map(|j| a[j] * r[i - j]).sum();
        let k = -acc / err;
        let prev = a.clone();
        for j in 1..i {
            a[j] = prev[j] + k * prev[i - j];
        }
        a[i] = k;
        err *= 1.0 - k * k;
        if err <= 0.0 {
            return None;
        }
    }
    Some(a)
}

/// Roots of z^p + a1 z^(p-1) + .. + ap via Durand-Kerner.
fn poly_roots(a: &[f64]) -> Vec<Complex<f64>> {
    let p = a.len() - 1;
    let eval = |z: Complex<f64>| a.iter().fold(Complex::new(0.0, 0.0), |acc, &c| acc * z + c);
    let seed = Complex::new(0.4, 0.9);
    let mut roots: Vec<Complex<f64>> = (0..p).map(|k| seed.powu(k as u32)).collect();
    for _ in 0..500 {
        let mut max_step = 0.0f64;
        for i in 0..p {
            let denom = (0..p)
                .filter(|&j| j != i)
                .fold(Complex::new(1.0, 0.0), |d, j| d * (roots[i] - roots[j]));
            if denom.norm() < 1e-300 {
                continue;
            }
            let step = eval(roots[i]) / denom;
            roots[i] -= step;
            max_step = max_step.max(step.norm());
        }
        if max_step < 1e-12 {
            break;
        }
    }
    roots
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    /// Impulse train at `f0` through a cascade of 2nd-order resonators (a classic source-filter vowel).
    pub(crate) fn vowel(f0: f32, formants: [(f32, f32); 3], n: usize) -> Vec<f32> {
        let period = (SR / f0).round() as usize;
        let mut x: Vec<f64> = (0..n)
            .map(|i| if i % period == 0 { 1.0 } else { 0.0 })
            .collect();
        // Glottal tilt (-12 dB/oct) plus lip radiation (+6 dB/oct) is about -6 dB/oct overall,
        // which pre-emphasis then flattens. A bare impulse train would be unrealistically bright.
        let mut prev = 0.0;
        for v in x.iter_mut() {
            prev = *v + 0.98 * prev;
            *v = prev;
        }
        for (f, bw) in formants {
            let r = (-PI * bw as f64 / SR as f64).exp();
            let (c1, c2) = (2.0 * r * (2.0 * PI * f as f64 / SR as f64).cos(), -r * r);
            let (mut y1, mut y2) = (0.0, 0.0);
            for v in x.iter_mut() {
                let y = *v + c1 * y1 + c2 * y2;
                y2 = y1;
                y1 = y;
                *v = y;
            }
        }
        let peak = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        x.iter().map(|v| (v / peak * 0.5) as f32).collect()
    }

    fn assert_close(got: [f32; 3], want: [f32; 3], tol: f32) {
        assert_close_f0(got, want, tol, 0.0);
    }

    /// LPC locks onto harmonics: an estimate may be off by up to half the harmonic spacing (f0 / 2),
    /// which matters most for low F1 at higher f0. That is a known limit of the method, not a bug.
    fn assert_close_f0(got: [f32; 3], want: [f32; 3], tol: f32, f0: f32) {
        for i in 0..3 {
            let allowed = (want[i] * tol).max(f0 / 2.0);
            assert!(
                (got[i] - want[i]).abs() <= allowed,
                "F{} expected ~{} got {} (all: {got:?})",
                i + 1,
                want[i],
                got[i]
            );
        }
    }

    #[test]
    fn recovers_formants_of_synthetic_vowels() {
        // (name, F1/F2/F3 with bandwidths) from classic Peterson & Barney-style averages.
        let vowels = [
            ("a", [(700.0, 80.0), (1220.0, 90.0), (2600.0, 120.0)]),
            ("i", [(270.0, 60.0), (2290.0, 100.0), (3010.0, 120.0)]),
            ("u", [(300.0, 60.0), (870.0, 80.0), (2240.0, 120.0)]),
            ("e", [(530.0, 70.0), (1840.0, 90.0), (2480.0, 120.0)]),
        ];
        for f0 in [110.0, 145.0, 180.0] {
            for (name, fm) in vowels {
                let got = estimate(&vowel(f0, fm, 2048), SR)
                    .unwrap_or_else(|| panic!("/{name}/ at f0={f0}: no formants"));
                assert_close_f0(got, [fm[0].0, fm[1].0, fm[2].0], 0.08, f0);
            }
        }
    }

    #[test]
    fn works_without_decimation_at_16khz() {
        // Factor-1 path (no decimation): must not assume 48 kHz.
        let sr = 16_000.0f64;
        let period = (sr / 120.0).round() as usize;
        let mut x: Vec<f64> = (0..1024)
            .map(|i| if i % period == 0 { 1.0 } else { 0.0 })
            .collect();
        for (f, bw) in [(700.0, 80.0), (1220.0, 90.0), (2600.0, 120.0)] {
            let r = (-PI * bw / sr).exp();
            let (c1, c2) = (2.0 * r * (2.0 * PI * f / sr).cos(), -r * r);
            let (mut y1, mut y2) = (0.0, 0.0);
            for v in x.iter_mut() {
                let y = *v + c1 * y1 + c2 * y2;
                y2 = y1;
                y1 = y;
                *v = y;
            }
        }
        let peak = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let x: Vec<f32> = x.iter().map(|v| (v / peak * 0.5) as f32).collect();
        assert_close(
            estimate(&x, sr as f32).unwrap(),
            [700.0, 1220.0, 2600.0],
            0.08,
        );
    }

    #[test]
    fn silence_has_no_formants() {
        assert!(estimate(&vec![0.0; 2048], SR).is_none());
    }

    #[test]
    fn too_short_has_no_formants() {
        assert!(estimate(&[0.1; 100], SR).is_none());
    }

    #[test]
    fn analyze_gates_formants_on_voicing() {
        use crate::dsp::{analyze, pitch::PitchConfig};
        let cfg = PitchConfig::default();
        let voiced = vowel(
            150.0,
            [(700.0, 80.0), (1220.0, 90.0), (2600.0, 120.0)],
            4096,
        );
        let a = analyze(&voiced[..crate::dsp::WINDOW], SR, &cfg);
        assert!(a.pitch_hz.is_some() && a.formants.is_some(), "{a:?}");

        let mut s = 99u32;
        let noise: Vec<f32> = (0..crate::dsp::WINDOW)
            .map(|_| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                ((s >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 0.5
            })
            .collect();
        let a = analyze(&noise, SR, &cfg);
        assert!(a.pitch_hz.is_none() && a.formants.is_none());
    }
}
