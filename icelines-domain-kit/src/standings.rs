//! Normalized standings record shared by sources and season projections.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamStandingInput {
    pub team: String,
    pub conference: Option<String>,
    pub division: Option<String>,
    pub games_played: u32,
    pub wins: u32,
    pub losses: u32,
    pub overtime_losses: u32,
    pub points: u32,
    pub points_percentage: f32,
    pub regulation_wins: Option<u32>,
    pub goal_differential: i32,
    pub league_rank: Option<u32>,
    pub conference_rank: Option<u32>,
    pub division_rank: Option<u32>,
    pub wild_card_rank: Option<u32>,
}
