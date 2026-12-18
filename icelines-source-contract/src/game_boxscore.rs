//! Boxscore inputs for game detail views.

use std::{future::Future, pin::Pin};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameBoxscoreInput {
    pub game_id: u64,
    pub away_abbrev: String,
    pub home_abbrev: String,
    pub away_score: u8,
    pub home_score: u8,
    pub game_state: Option<String>,
    pub last_period: Option<String>,
    pub goals: Vec<GameGoalInput>,
    pub goalies: Vec<GameGoalieInput>,
    pub away_skaters: Vec<GameSkaterInput>,
    pub home_skaters: Vec<GameSkaterInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameGoalieInput {
    pub player_id: u32,
    pub player_name: String,
    pub team_abbrev: String,
    pub saves: u32,
    pub shots: u32,
    pub decision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameGoalInput {
    pub period: u8,
    pub period_type: String,
    pub time_in_period: String,
    pub scorer_team: String,
    pub scorer_name: String,
    pub assist1_name: Option<String>,
    pub assist2_name: Option<String>,
    pub away_score: u8,
    pub home_score: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameSkaterInput {
    pub player_id: u32,
    pub player_name: String,
    pub position: String,
    pub toi_seconds: u32,
    pub sog: u32,
    pub hits: u32,
    pub blocked_shots: u32,
    pub takeaways: u32,
    pub giveaways: u32,
    pub goals: u32,
    pub assists: u32,
    pub plus_minus: i32,
}

pub type BoxscoreResponse<'a> =
    Pin<Box<dyn Future<Output = Result<GameBoxscoreInput, String>> + Send + 'a>>;

pub trait GameBoxscoreProvider: Send + Sync {
    fn fetch_boxscore(&self, game_id: u64) -> BoxscoreResponse<'_>;
}
