//! A completed game outcome for joining against a forecast snapshot.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamGamePredictionOutcomeInput {
    pub season: u32,
    pub game_id: u64,
    pub outcome_recorded_at: DateTime<Utc>,
    pub home_won: bool,
    pub source_fingerprint: String,
}
