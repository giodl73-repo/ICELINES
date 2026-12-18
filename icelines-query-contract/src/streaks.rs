//! Cached game and shot inputs for player and team streak views.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::season::Season;
use crate::season_stats::SeasonType;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerGameLineInput {
    pub game_id: u64,
    pub date: Option<String>,
    pub player_id: u32,
    pub player_name: String,
    pub team: String,
    pub opponent: String,
    pub goals: u32,
    pub assists: u32,
}

impl PlayerGameLineInput {
    pub fn points(&self) -> u32 {
        self.goals + self.assists
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerShotLineInput {
    pub game_id: u64,
    pub date: Option<String>,
    pub player_id: u32,
    pub player_name: String,
    pub team: String,
    pub opponent: String,
    pub shots_on_goal: u32,
    pub shot_attempts: u32,
}

/// Selects the part of the cache a streak view can use.
pub enum StreakSelection<'a> {
    Player(u32),
    Team {
        team: &'a str,
        season: Season,
        season_type: SeasonType,
    },
}

/// Game inputs and coverage evidence from one streak read.
#[derive(Default)]
pub struct StreakInputs {
    pub lines: Vec<PlayerGameLineInput>,
    pub shot_lines: Vec<PlayerShotLineInput>,
    pub play_by_play_source_loaded: bool,
}

/// Reads streak inputs from the configured data directory.
pub trait StreakProvider: Send + Sync {
    fn load(
        &self,
        data_root: &Path,
        selection: StreakSelection<'_>,
    ) -> Result<StreakInputs, String>;
}
