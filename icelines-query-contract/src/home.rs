//! Leader previews consumed by home and dashboard views.

use icelines_domain_kit::{
    identity::PlayerId,
    teams::{Position, TeamAbbr},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq)]
pub struct HomeLeaders {
    pub top_skaters: Vec<HomeSkaterRow>,
    pub top_goalies: Vec<HomeGoalieRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeSkaterRow {
    pub player_id: PlayerId,
    pub display_name: String,
    pub position: Position,
    pub team: TeamAbbr,
    pub gp: u32,
    pub goals: u32,
    pub assists: u32,
    pub points: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeGoalieRow {
    pub player_id: PlayerId,
    pub display_name: String,
    pub team: TeamAbbr,
    pub gp: u32,
    pub wins: u32,
    pub losses: u32,
    pub shutouts: u32,
    pub save_pct: Option<f32>,
    pub goals_against_average: Option<f32>,
}
