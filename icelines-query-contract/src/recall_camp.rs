//! Training-camp evidence consumed by AHL recall readiness.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy)]
pub struct RecallCampPlayerEvidence {
    pub projected_score: f64,
    pub gp_confidence: f64,
    pub make_probability: f64,
}

pub struct RecallCampForecast {
    pub players: BTreeMap<u32, RecallCampPlayerEvidence>,
    pub fingerprint: String,
}

/// Validates the forecast and projects the evidence needed for recall.
pub trait RecallTrainingCamp {
    fn recall_evidence(&self, target_season: u32) -> Result<RecallCampForecast, String>;
}
