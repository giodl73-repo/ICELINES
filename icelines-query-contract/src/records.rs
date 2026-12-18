//! Source records consumed by player and team record queries.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerGoalRecordInput {
    pub game_id: u64,
    pub date: Option<String>,
    pub scorer_id: Option<u32>,
    pub scorer_name: String,
    pub scorer_team: String,
    pub opponent_team: String,
    pub period: u8,
    pub time_in_period: String,
    pub goalie_id: Option<u32>,
    pub goalie_name: Option<String>,
    pub empty_net: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FightRecordInput {
    pub game_id: u64,
    pub date: Option<String>,
    pub player_id: u32,
    pub player_name: String,
    pub player_team: String,
    pub opponent_id: u32,
    pub opponent_name: String,
    pub opponent_team: String,
    pub period: u8,
    pub time_in_period: String,
}

pub trait RecordsProvider: Send + Sync {
    fn goals(&self) -> anyhow::Result<Vec<PlayerGoalRecordInput>>;
    fn play_by_play_goals(&self) -> anyhow::Result<Vec<PlayerGoalRecordInput>>;
    fn fights(&self) -> anyhow::Result<Vec<FightRecordInput>>;
}
