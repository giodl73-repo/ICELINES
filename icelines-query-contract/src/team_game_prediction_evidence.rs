//! Shared evidence supplied to game prediction and historical replay.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeamGameForecastVintage {
    Preseason,
    GameMorning,
    PregameConfirmed,
}

impl TeamGameForecastVintage {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Preseason => "preseason",
            Self::GameMorning => "game_morning",
            Self::PregameConfirmed => "pregame_confirmed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeamGameEvidenceState {
    Confirmed,
    Reported,
    Modeled,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamGamePredictionTeamEvidence {
    pub team: String,
    pub roster_strength: Option<f64>,
    pub roster_state: TeamGameEvidenceState,
    pub availability_strength: Option<f64>,
    pub availability_state: TeamGameEvidenceState,
    /// Dressed-skater value above/below the team's frozen expected 12F/6D,
    /// measured on the shared player-value scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineup_impact: Option<f64>,
    #[serde(
        default = "unavailable_evidence_state",
        skip_serializing_if = "is_unavailable_evidence_state"
    )]
    pub lineup_impact_state: TeamGameEvidenceState,
    pub goalie_quality: Option<f64>,
    pub goalie_state: TeamGameEvidenceState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goalie_player_id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goalie_form_quality: Option<f64>,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub goalie_form_appearances: usize,
    #[serde(
        default = "unavailable_evidence_state",
        skip_serializing_if = "is_unavailable_evidence_state"
    )]
    pub goalie_form_state: TeamGameEvidenceState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goalie_workload_readiness: Option<f64>,
    pub xg_share: Option<f64>,
    pub xg_games: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opponent_adjusted_xg_share: Option<f64>,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub opponent_adjusted_xg_games: usize,
    pub special_teams_strength: Option<f64>,
    pub special_teams_games: usize,
    pub matchup_suitability: Option<f64>,
    pub matchup_state: TeamGameEvidenceState,
    pub source_fingerprints: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamGamePredictionEvidenceInput {
    pub game_id: u64,
    pub forecast_at: DateTime<Utc>,
    pub captured_at: DateTime<Utc>,
    pub away: TeamGamePredictionTeamEvidence,
    pub home: TeamGamePredictionTeamEvidence,
}

fn is_zero_usize(value: &usize) -> bool {
    *value == 0
}

fn unavailable_evidence_state() -> TeamGameEvidenceState {
    TeamGameEvidenceState::Unavailable
}

fn is_unavailable_evidence_state(value: &TeamGameEvidenceState) -> bool {
    *value == TeamGameEvidenceState::Unavailable
}
