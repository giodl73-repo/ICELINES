//! Normalized MoneyPuck rows shared by ingestion and analysis.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// One game of MoneyPuck pair/trio results. Player IDs come from `lineId`,
/// which concatenates the two or three seven-digit NHL player IDs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoneyPuckLineGameRow {
    pub line_id: String,
    pub player_ids: Vec<u32>,
    pub name: String,
    pub season: u32,
    pub game_id: u64,
    pub date: NaiveDate,
    pub team: String,
    pub opponent: String,
    pub home: bool,
    pub position: String,
    pub situation: String,
    pub ice_time_seconds: f64,
    pub score_venue_adjusted_xg_for: f64,
    pub score_venue_adjusted_xg_against: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoneyPuckLineSummaryRow {
    pub line_id: String,
    pub player_ids: Vec<u32>,
    pub name: String,
    pub season: u32,
    pub team: String,
    pub position: String,
    pub situation: String,
    pub games_played: u32,
    pub ice_time_seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoneyPuckSkaterGameRow {
    pub player_id: u32,
    pub season: u32,
    pub game_id: u64,
    pub date: NaiveDate,
    pub team: String,
    pub opponent: String,
    pub position: String,
    pub situation: String,
    pub ice_time_seconds: f64,
    pub score_venue_adjusted_on_ice_xg_for: f64,
    pub score_venue_adjusted_on_ice_xg_against: f64,
    pub offensive_zone_shift_starts: f64,
    pub defensive_zone_shift_starts: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoneyPuckGoalieGameRow {
    pub player_id: u32,
    pub season: u32,
    pub game_id: u64,
    pub date: NaiveDate,
    pub team: String,
    pub opponent: String,
    pub situation: String,
    pub ice_time_seconds: f64,
    pub expected_goals_against: f64,
    pub goals_against: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoneyPuckTeamGameRow {
    pub season: u32,
    pub game_id: u64,
    pub date: NaiveDate,
    pub team: String,
    pub opponent: String,
    pub home: bool,
    pub situation: String,
    pub ice_time_seconds: f64,
    pub score_venue_adjusted_xg_for: f64,
    pub score_venue_adjusted_xg_against: f64,
}

#[derive(Debug, thiserror::Error)]
pub enum MoneyPuckGoalieGameError {
    #[error("MoneyPuck goalie game CSV missing required column(s): {0}")]
    MissingColumns(String),
    #[error("MoneyPuck goalie game CSV parse error: {0}")]
    Csv(#[from] csv::Error),
    #[error("invalid MoneyPuck goalie game row: {0}")]
    InvalidRow(String),
    #[error("no eligible MoneyPuck appearances for goalie {player_id} before {before_date}")]
    NoEligibleAppearances {
        player_id: u32,
        before_date: NaiveDate,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum MoneyPuckTeamGameError {
    #[error("MoneyPuck team game CSV missing required column(s): {0}")]
    MissingColumns(String),
    #[error("MoneyPuck team game CSV parse error: {0}")]
    Csv(#[from] csv::Error),
    #[error("invalid MoneyPuck team game row: {0}")]
    InvalidRow(String),
    #[error("no eligible MoneyPuck games for {team} before {before_date}")]
    NoEligibleGames {
        team: String,
        before_date: NaiveDate,
    },
}
