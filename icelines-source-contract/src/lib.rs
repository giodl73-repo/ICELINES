//! Decoded source records shared by IceLines parsers and normalization.
#![deny(unsafe_code)]

pub mod draft_pick_ownership;
pub mod gamecenter_scoring;
pub mod official_identity_candidates;
pub mod player_awards;
pub mod rinkcraft_achievements;
pub mod rinkcraft_deployment;
pub mod rinkcraft_edge;
pub mod rinkcraft_goalie_events;
pub mod rinkcraft_pressure;
pub mod rinkcraft_shot_inputs;
pub mod rinkcraft_skater_context;
pub mod rinkcraft_unit_links;
pub mod source_facts;
pub mod standings;
pub mod teams;

use serde::{Deserialize, Serialize};

/// One raw NHL API row from a Tier-1 endpoint. Implementors expose
/// the `seasonId` field for the per-endpoint fence (DI-29).
///
/// `load_report_with_fallback<R>` (in `icelines-fetch::stats_loader`)
/// requires `R: Tier1Row + DeserializeOwned`. For each row in a loaded
/// file, the loader calls `row.season_id()` and fails
/// `LoadError::SeasonIdMismatch` if any row's id disagrees with the
/// requested season. `None` is the bundled-trust path (pre-Hart.6
/// fixtures didn't carry seasonId on every row); the loader skips
/// the fence for those rows.
pub trait Tier1Row {
    /// `seasonId` from the API row if present. `None` for hand-edited
    /// or pre-Hart.6 fixtures.
    fn season_id(&self) -> Option<u32>;
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkaterBio {
    pub player_id: u32,
    pub skater_full_name: String,
    pub games_played: u32,
    pub goals: u32,
    pub assists: u32,
    pub current_team_abbrev: Option<String>, // null for retired/unsigned players
    pub position_code: String,
    pub birth_date: Option<String>,
    pub birth_country: Option<String>,
    pub nationality_code: Option<String>,
    pub shoots_catches: Option<String>,
    pub draft_year: Option<u32>,
    pub draft_round: Option<u32>,
    pub draft_overall: Option<u32>,
    pub birth_city: Option<String>,
    pub birth_state_province_code: Option<String>,
    pub height: Option<u32>,
    pub weight: Option<u32>,
    pub first_season_for_game_type: Option<u32>,
    pub is_in_hall_of_fame_yn: Option<String>,
    pub last_name: String,
    pub points: u32,
    /// `seasonId` from the NHL API (e.g. `20242025`). The live API
    /// includes this in every row; bundled bios pre-Hart.6 lack it.
    /// Loader rejects rows where `season_id != requested_season` per
    /// Hart.6.4 — when `None`, the check is skipped (bundled trust).
    #[serde(default)]
    pub season_id: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkaterStats {
    pub player_id: u32,
    pub games_played: u32,
    pub goals: u32,
    pub assists: u32,
    pub points: u32,
    pub points_per_game: f32,
    pub pp_goals: u32,
    pub pp_points: u32,
    pub sh_goals: u32,
    pub sh_points: u32,
    pub game_winning_goals: u32,
    pub ot_goals: u32,
    pub shots: u32,
    #[serde(rename = "shootingPct", alias = "shootingPctg")]
    pub shooting_pctg: Option<f32>, // null for players with 0 shots
    pub plus_minus: i32,
    pub time_on_ice_per_game: Option<f32>,
    pub faceoff_win_pct: Option<f32>, // null for non-centers
    /// `seasonId` from the NHL API (e.g. `20242025`). Every bundled
    /// stats.json row carries it (verified 2026-05-01); the live API
    /// returns it on every row. Loader rejects mismatched rows per
    /// Hart.6.4. `Option` (with `serde(default)`) only as a safety
    /// net for hand-edited fixtures.
    #[serde(default)]
    pub season_id: Option<u32>,

    /// Comma-separated team abbrevs the player suited up for in this
    /// season — e.g. `"SEA"`, or `"SEA,NYR"` for a mid-season trade.
    /// Critical for the career table: `bios.currentTeamAbbrev` always
    /// reflects the player's *current* team regardless of which
    /// season's bios you query, so historical seasons need this
    /// per-row field instead. `Option` so older bundled files (pre-
    /// 2026-05) that omit it don't fail to deserialize.
    #[serde(default)]
    pub team_abbrevs: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkaterRealtime {
    pub player_id: u32,
    pub hits: u32,
    #[serde(rename = "blockedShots")]
    pub blocked_shots: u32,
    pub missed_shots: u32,
    pub giveaways: u32,
    pub takeaways: u32,
    /// Phase Lindsay L.7a fix — `pim` was removed from
    /// `/stats/rest/en/skater/realtime` upstream (verified 2026-05-03;
    /// PIM now lives only on `/skater/summary`). Make Optional with
    /// `#[serde(default)]` so the deserializer doesn't fail; load
    /// pipeline fills from the summary endpoint via a downstream merge.
    #[serde(default, rename = "pim")]
    pub pim: Option<u32>,
}

/// One row from `/stats/rest/en/skater/timeonice`.
///
/// Durations are seconds. Per-game values retain the API's fractional
/// precision until the repository adapter rounds them to whole seconds.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkaterTimeOnIce {
    pub player_id: u32,
    #[serde(default)]
    pub season_id: Option<u32>,
    pub time_on_ice: u32,
    pub time_on_ice_per_game: f32,
    pub ev_time_on_ice: u32,
    pub ev_time_on_ice_per_game: f32,
    pub pp_time_on_ice: u32,
    pub pp_time_on_ice_per_game: f32,
    pub sh_time_on_ice: u32,
    pub sh_time_on_ice_per_game: f32,
    #[serde(default)]
    pub ot_time_on_ice: Option<u32>,
    pub shifts: u32,
    pub shifts_per_game: f32,
    pub time_on_ice_per_shift: f32,
}

impl Tier1Row for SkaterTimeOnIce {
    fn season_id(&self) -> Option<u32> {
        self.season_id
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalieStats {
    pub player_id: u32,
    pub goalie_full_name: String,
    pub last_name: String,
    /// Comma-separated abbrevs when traded mid-season (e.g. "BOS,OTT").
    pub team_abbrevs: String,
    pub season_id: u32,
    pub shoots_catches: Option<String>,
    pub games_played: u32,
    pub games_started: u32,
    pub wins: u32,
    pub losses: u32,
    pub ot_losses: Option<u32>,
    pub ties: Option<u32>,
    pub shots_against: u32,
    pub goals_against: u32,
    pub saves: u32,
    /// Save percentage as a 0.0..=1.0 decimal. Null when shots_against=0.
    #[serde(rename = "savePct", alias = "savePctg")]
    pub save_pct: Option<f32>,
    /// Goals-against average. Null when games_played=0.
    pub goals_against_average: Option<f32>,
    pub shutouts: u32,
    pub time_on_ice: u32, // seconds
    /// Goalie scoring (rare but real — empty-net assists, occasional goals).
    pub goals: u32,
    pub assists: u32,
    pub points: u32,
    pub penalty_minutes: u32,
}

impl GoalieStats {
    /// True iff this goalie meets the league's typical "qualifying"
    /// threshold for SV% / GAA leaderboards. Default 15 GP — matches
    /// the NHL.com convention for the Vezina-eligibility filter.
    pub fn qualified(&self, min_gp: u32) -> bool {
        self.games_played >= min_gp
    }

    /// Primary team abbrev — for traded goalies, returns the first one
    /// listed in `team_abbrevs` (chronologically the earlier stop).
    pub fn primary_team(&self) -> &str {
        self.team_abbrevs.split(',').next().unwrap_or("").trim()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyPuckStats {
    pub player_id: u32,
    pub xg_all: f32,
    pub xg_per_60: f32,
    pub cf_pct_5v5: f32,
    pub ff_pct_5v5: f32,
    pub on_ice_xg_for_5v5: f32,
    pub on_ice_xg_against_5v5: f32,
    pub xgf_pct_5v5: f32,
}

pub mod transactions;
