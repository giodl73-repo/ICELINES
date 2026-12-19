//! Shared evidence and summary records for daily fantasy workflows.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyTodayState {
    Ready,
    Provisional,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyTodayReadinessRow {
    pub workflow: String,
    pub state: FantasyTodayState,
    pub reason_code: Option<String>,
    pub message: String,
    pub recovery_command: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyTodayEvidenceRow {
    pub source_family: String,
    pub authority_scope: String,
    pub state: FantasyTodayState,
    pub observed_at: Option<String>,
    pub fetched_at: Option<String>,
    pub detail: String,
    pub recovery_command: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyTodayGoalieSummary {
    pub minimum_appearances: u8,
    pub current_appearances: f64,
    pub expected_total_appearances: f64,
    pub confirmed_floor_total_appearances: f64,
    pub minimum_at_risk: bool,
    pub refreshes_due_now: usize,
    pub safety_checks_due_now: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyTodayAcquisitionSummary {
    pub limit: u8,
    pub used: u8,
    pub remaining: u8,
    pub proactive_remaining: u8,
    pub can_add: bool,
    pub can_proactively_add: bool,
}
