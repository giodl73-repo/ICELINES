//! Portable scoring rows and their game-window invariants.

use std::collections::BTreeSet;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameScoring {
    pub player_id: u32,
    pub skater_full_name: String,
    pub position_code: String,
    pub team_abbrev: String,
    pub game_id: u64,
    pub game_date: NaiveDate,
    pub games_played: u32,
    pub goals: u32,
    pub assists: u32,
    pub points: u32,
    pub ev_points: u32,
    pub pp_points: u32,
    pub sh_points: u32,
}

/// Validate the limits shared by capture validation and scoring.
pub fn validate_scoring_window(
    from: NaiveDate,
    to: NaiveDate,
    game_type: u8,
) -> Result<(), String> {
    if from > to {
        return Err("start date must be on or before end date".into());
    }
    if !matches!(game_type, 2 | 3) {
        return Err("game type must be regular or playoff".into());
    }
    Ok(())
}

/// Validate the per-game payload before any aggregation.
pub fn validate_scoring_rows(
    games: &[GameScoring],
    team: &str,
    from: NaiveDate,
    to: NaiveDate,
    game_type: u8,
) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for g in games {
        if g.team_abbrev != team
            || g.game_date < from
            || g.game_date > to
            || g.game_id / 10000 % 100 != u64::from(game_type)
            || g.games_played != 1
        {
            return Err("source row is outside requested team/date/game-type scope".into());
        }
        if !seen.insert((g.game_id, g.player_id)) {
            return Err("duplicate player/game record".into());
        }
        if g.points != g.goals + g.assists || g.points != g.ev_points + g.pp_points + g.sh_points {
            return Err("source scoring breakdown does not reconcile".into());
        }
    }
    Ok(())
}
