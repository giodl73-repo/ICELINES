//! Numeric player inputs shared by Rinkcraft adapters and scoring.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub player_id: u32,
    pub group: String,
    pub games: u32,
    pub minutes: f64,
    /// Counts use per-60 rates; skating uses mph/bursts; goalies also use save fractions and a rebound ratio.
    pub metrics: BTreeMap<String, f64>,
}
