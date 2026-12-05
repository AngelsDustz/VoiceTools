//! Per-session summary stats (no audio). TODO: persist as versioned JSON in the XDG data dir.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionSummary {
    pub version: u32,
    pub started_unix: u64,
    pub duration_s: u32,
    pub min_hz: Option<f32>,
    pub max_hz: Option<f32>,
    pub mean_hz: Option<f32>,
}
