//! Decoded player award rows from the NHL player landing response.

use icelines_domain_kit::season::Season;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerAwardSeasonRow {
    pub season: Season,
    pub game_type_id: u8,
    pub games_played: Option<u32>,
    pub goals: Option<u32>,
    pub assists: Option<u32>,
    pub points: Option<u32>,
    pub plus_minus: Option<i32>,
    pub pim: Option<u32>,
    pub hits: Option<u32>,
    pub blocked_shots: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerAwardRow {
    pub trophy: String,
    pub seasons: Vec<PlayerAwardSeasonRow>,
}
