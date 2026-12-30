//! Cached game lines and background career enrichment for favorites.

use icelines_domain_kit::{entity::EntityRef, teams::TeamAbbr};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, future::Future, pin::Pin};

pub type PlayerAugmentation<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;

pub trait FavoritesEvidence<Line>: Send + Sync {
    fn skater_lines(&self, date: &str, player_ids: &[u32]) -> BTreeMap<u32, Line>;

    fn augment_player<'a>(
        &'a self,
        display: &'a str,
        normalized: &'a str,
    ) -> PlayerAugmentation<'a>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HomeAway {
    Home,
    Away,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameResult {
    Win,
    Loss,
    OtLoss,
    InProgress,
}

/// Mirrors NHL API `gameState` field. Foster treats `Off` and
/// `Final` as interchangeable for stat-gating — both mean the
/// boxscore is locked and hits/blocks/etc. are real values rather
/// than the API's defaulted zeros.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum GameState {
    Fut,
    Pre,
    Live,
    Final,
    Off,
}

impl GameState {
    /// True iff the boxscore stats can be trusted as final values
    /// (not the NHL API's defaulted zeros for in-progress games).
    pub fn is_finalized(self) -> bool {
        matches!(self, Self::Final | Self::Off)
    }
}

/// Goalie decision per NHL boxscore. `None` means relief appearance
/// without a decision attached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decision {
    #[serde(rename = "W")]
    Win,
    #[serde(rename = "L")]
    Loss,
    #[serde(rename = "OTL")]
    OtLoss,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkaterNightLine {
    pub player: EntityRef,
    /// Team in THIS game (mid-day-trade-aware — comes from boxscore,
    /// not the favorited-team registry).
    pub team: TeamAbbr,
    pub opponent: TeamAbbr,
    pub home_or_away: HomeAway,
    pub team_score: u32,
    pub opponent_score: u32,
    pub result: GameResult,
    pub goals: u32,
    pub assists: u32,
    pub points: u32,
    pub plus_minus: i32,
    pub shots: Option<u32>,
    /// `None` when game state ∈ {FUT, PRE, LIVE} — NHL API defaults
    /// these to 0 mid-game. Real value once Final/Off.
    pub hits: Option<u32>,
    pub blocks: Option<u32>,
    pub pim: Option<u32>,
    pub takeaways: Option<u32>,
    pub giveaways: Option<u32>,
    pub toi_seconds: Option<u32>,
    pub power_play_goals: u32,
    pub power_play_assists: u32,
    pub shorthanded_goals: u32,
    pub game_state: GameState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalieNightLine {
    pub player: EntityRef,
    pub team: TeamAbbr,
    pub opponent: TeamAbbr,
    pub home_or_away: HomeAway,
    pub team_score: u32,
    pub opponent_score: u32,
    pub games_started: bool,
    pub decision: Option<Decision>,
    pub saves: u32,
    pub shots_against: u32,
    pub goals_against: u32,
    pub save_pct: f32,
    pub gaa: f32,
    pub toi_seconds: Option<u32>,
    pub shutout: bool,
    pub game_state: GameState,
}

impl SkaterNightLine {
    /// Compute `result` from team / opponent scores + game state.
    /// Tied scores at non-final state map to `InProgress`; tied at
    /// Final/Off is impossible in the NHL (always a shootout winner)
    /// so we default to `OtLoss` for the trailing perspective if
    /// somehow encountered.
    pub fn classify_result(
        team_score: u32,
        opponent_score: u32,
        game_state: GameState,
    ) -> GameResult {
        if !game_state.is_finalized() {
            return GameResult::InProgress;
        }
        if team_score > opponent_score {
            GameResult::Win
        } else if team_score < opponent_score {
            // OT/SO loss is encoded in NHL boxscores via
            // `gameOutcome.lastPeriodType`; we don't see it here.
            // Caller (Foster.3 boxscore parser) sets `OtLoss` when
            // appropriate. Default to plain Loss; rollup math then
            // double-checks against the boxscore's outcome field.
            GameResult::Loss
        } else {
            GameResult::OtLoss
        }
    }

    /// Hits/blocks/pim/takeaways/giveaways must be `None` mid-game
    /// because the NHL API zero-defaults those fields. Caller should
    /// pass the raw integer + game_state and let this helper decide
    /// what to record.
    pub fn gate_finalized(value: u32, state: GameState) -> Option<u32> {
        if state.is_finalized() {
            Some(value)
        } else {
            None
        }
    }
}

impl GoalieNightLine {
    /// Save % = 1 - GA/SA. Zero-shots = 1.000 (nothing to save means
    /// the shutout is perfect). Caller passes raw integers from the
    /// boxscore.
    pub fn compute_save_pct(saves: u32, shots_against: u32) -> f32 {
        if shots_against == 0 {
            return 1.0;
        }
        saves as f32 / shots_against as f32
    }

    /// GAA = goals_against / (toi_minutes / 60). Zero-TOI returns 0.
    pub fn compute_gaa(goals_against: u32, toi_seconds: u32) -> f32 {
        if toi_seconds == 0 {
            return 0.0;
        }
        let toi_hours = toi_seconds as f32 / 3600.0;
        goals_against as f32 / toi_hours
    }

    /// Multi-goalie picker (SCOUT H5):
    ///
    /// - prefer the goalie with `decision != None` (W/L/OTL)
    /// - if none has a decision, pick the longest TOI
    /// - returns the index into the input slice
    ///
    /// Returns `None` when the slice is empty.
    pub fn primary_goalie<F>(
        goalies: &[F],
        get: impl Fn(&F) -> (Option<Decision>, u32),
    ) -> Option<usize> {
        if goalies.is_empty() {
            return None;
        }
        // First pass: any with a decision?
        let with_decision: Vec<usize> = (0..goalies.len())
            .filter(|i| get(&goalies[*i]).0.is_some())
            .collect();
        if !with_decision.is_empty() {
            // If multiple have decisions, take the longest TOI among them.
            return with_decision
                .into_iter()
                .max_by_key(|i| get(&goalies[*i]).1);
        }
        // No decisions — fall back to longest TOI.
        (0..goalies.len()).max_by_key(|i| get(&goalies[*i]).1)
    }
}
