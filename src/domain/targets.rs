//! User-editable target zones. Presets are starting points, not clinical advice.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Targets {
    pub pitch_hz: (f32, f32),
    // TODO: F1/F2 zone and brightness range once resonance is implemented.
}

impl Default for Targets {
    /// Placeholder feminization starting point; see "Open questions" in agents.md.
    fn default() -> Self {
        Self {
            pitch_hz: (170.0, 220.0),
        }
    }
}

/// Slider/limit bounds for the pitch target, in Hz.
pub const PITCH_TARGET_MIN: f32 = 80.0;
pub const PITCH_TARGET_MAX: f32 = 400.0;

impl Targets {
    /// Keep `low <= high` by moving the low edge down to `high` if needed.
    pub fn set_low(&mut self, hz: f32) {
        self.pitch_hz.0 = hz.clamp(PITCH_TARGET_MIN, self.pitch_hz.1);
    }

    pub fn set_high(&mut self, hz: f32) {
        self.pitch_hz.1 = hz.clamp(self.pitch_hz.0, PITCH_TARGET_MAX);
    }

    /// Repair values from a hand-edited config: clamp to limits and order the edges.
    pub fn sanitized(mut self) -> Self {
        let (a, b) = self.pitch_hz;
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        self.pitch_hz = (
            lo.clamp(PITCH_TARGET_MIN, PITCH_TARGET_MAX),
            hi.clamp(PITCH_TARGET_MIN, PITCH_TARGET_MAX),
        );
        self
    }

    pub fn contains_pitch(&self, hz: f32) -> bool {
        (self.pitch_hz.0..=self.pitch_hz.1).contains(&hz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_cannot_cross() {
        let mut t = Targets::default();
        t.set_low(300.0);
        assert_eq!(t.pitch_hz.0, t.pitch_hz.1);
        t.set_high(100.0);
        assert!(t.pitch_hz.1 >= t.pitch_hz.0);
    }

    #[test]
    fn sanitize_orders_and_clamps() {
        let t = Targets {
            pitch_hz: (900.0, 10.0),
        }
        .sanitized();
        assert_eq!(t.pitch_hz, (PITCH_TARGET_MIN, PITCH_TARGET_MAX));
    }
}
