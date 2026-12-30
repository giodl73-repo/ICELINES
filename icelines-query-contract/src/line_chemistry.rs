//! Shared inputs for evidence-backed line chemistry.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const LINE_CHEMISTRY_EVIDENCE_SCHEMA: &str = "line_chemistry_evidence.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineChemistryEvidenceKind {
    ShiftAdjustedOutcome,
    ShiftDeployment,
    CoarseSameGame,
    SimulatedFit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LineChemistryEvidenceInput {
    pub schema: String,
    /// Exactly two or three stable player IDs. Ordering is immaterial.
    pub player_ids: Vec<u32>,
    pub team: String,
    pub evidence_cutoff_at: DateTime<Utc>,
    pub shared_games: u32,
    pub shared_minutes: f64,
    /// Residual performance from -1 through 1 after the declared baseline.
    /// Deployment-only evidence must leave this absent.
    pub performance_residual: Option<f64>,
    /// Exact shared-ice share from 0 through 1 when available.
    pub deployment_affinity: Option<f64>,
    pub kind: LineChemistryEvidenceKind,
    pub source_fingerprint: String,
}
