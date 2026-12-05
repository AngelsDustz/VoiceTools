//! Session pitch range tracking.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Range {
    pub min_hz: Option<f32>,
    pub max_hz: Option<f32>,
}

impl Range {
    pub fn observe(&mut self, hz: f32) {
        self.min_hz = Some(self.min_hz.map_or(hz, |m| m.min(hz)));
        self.max_hz = Some(self.max_hz.map_or(hz, |m| m.max(hz)));
    }
}
// TODO: sustained low/high notes (require N ms of stable voiced pitch) and mean pitch.

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_min_max() {
        let mut r = Range::default();
        for hz in [200.0, 150.0, 310.0, 220.0] {
            r.observe(hz);
        }
        assert_eq!((r.min_hz, r.max_hz), (Some(150.0), Some(310.0)));
    }
}
