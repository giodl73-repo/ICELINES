//! Normalized season records shared by IceLines readers.

use crate::{
    identity::PlayerId,
    teams::{Position, TeamAbbr},
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::season::Season;
pub use crate::season::SeasonType;

pub const MIN_GP: u32 = 10;

/// Games-played status for a player this season.
/// Using a proper enum prevents silent GP=0 and un-fetched states from
/// being treated the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GpStatus {
    /// GP data has not been fetched yet.
    Unfetched,
    /// Player dressed for zero games (not on active roster, AHL, injury from day 1).
    Zero,
    /// Player dressed but below MIN_GP threshold — pace projection unreliable.
    BelowThreshold(u32),
    /// Player is eligible for pace ranking.
    Eligible(u32),
}

impl GpStatus {
    pub fn from_gp(gp: u32) -> Self {
        match gp {
            0 => Self::Zero,
            n if n < MIN_GP => Self::BelowThreshold(n),
            n => Self::Eligible(n),
        }
    }

    pub fn gp(self) -> Option<u32> {
        match self {
            Self::BelowThreshold(n) | Self::Eligible(n) => Some(n),
            _ => None,
        }
    }

    pub fn is_eligible(self) -> bool {
        matches!(self, Self::Eligible(_))
    }
}

/// Pace-projected stats for a skater.
/// All values are per-82-game projections based on current season rate.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PaceScore {
    /// Points per 82 games = (goals + assists) / gp * 82
    pub pace_82: f64,
    /// Goals per 82 games = goals / gp * 82 (tiebreaker)
    pub goals_per_82: f64,
    /// Raw points this season (before projection)
    pub raw_points: u32,
    /// Games played this season
    pub gp: u32,
}

impl PaceScore {
    /// Sorting key: pace_82 desc, goals_per_82 desc, encoded in one f64.
    /// Encoding: pace_82 + goals_per_82 * 0.001 (goals never exceed 100)
    pub fn sort_key(self) -> f64 {
        self.pace_82 + self.goals_per_82 * 0.001
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StatTotals {
    pub gp: u32,
    pub goals: u32,
    pub assists: u32,
    pub points: u32,
    pub plus_minus: i32,
    pub pim: u32,
    pub shots: u32,
    #[serde(default)]
    pub shooting_pct: Option<f32>,
    #[serde(default)]
    pub toi_per_game_sec: Option<u32>,
    pub pp_goals: u32,
    pub pp_points: u32,
    /// Shorthanded goals. Hart.3.2 — added so fantasy SH-scoring
    /// schemes survive the Hart.5 legacy-Player deletion.
    #[serde(default)]
    pub sh_goals: u32,
    /// Shorthanded points (sh_goals + sh_assists). Hart.3.2.
    #[serde(default)]
    pub sh_points: u32,
    /// Game-winning goals.
    pub gwg: u32,
    /// Overtime goals. Hart.3.2 — added for fantasy OT-scoring.
    #[serde(default)]
    pub ot_goals: u32,
    #[serde(default)]
    pub faceoff_win_pct: Option<f32>,
    #[serde(default)]
    pub pace_score: Option<PaceScore>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RealtimeStats {
    pub hits: u32,
    pub blocked_shots: u32,
    pub takeaways: u32,
    pub giveaways: u32,
    /// Shots this player took that missed the net. Hart.3.2 — was on
    /// legacy Player but absent from Hart.1 RealtimeStats.
    #[serde(default)]
    pub missed_shots: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AdvancedStats {
    #[serde(default)]
    pub xg: Option<f64>,
    #[serde(default)]
    pub xg_per_60: Option<f64>,
    #[serde(default)]
    pub cf_pct: Option<f64>,
    #[serde(default)]
    pub ff_pct: Option<f64>,
    #[serde(default)]
    pub on_ice_xg_for: Option<f64>,
    #[serde(default)]
    pub on_ice_xg_against: Option<f64>,
    #[serde(default)]
    pub xgf_pct: Option<f64>,
}

/// Per-stint goalie counts for a mid-season-traded goalie.
/// `None` for skater stints.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GoalieStintStats {
    pub games_started: u32,
    pub wins: u32,
    pub losses: u32,
    #[serde(default)]
    pub ot_losses: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamStint {
    pub team: TeamAbbr,
    #[serde(default)]
    pub started: Option<String>,
    #[serde(default)]
    pub ended: Option<String>,
    pub gp: u32,
    pub goals: u32,
    pub assists: u32,
    pub points: u32,
    /// Per-stint goalie counts. `None` for skater stints.
    #[serde(default)]
    pub goalie: Option<GoalieStintStats>,
}

/// Goalie season-aggregate. Lives on `SeasonStats.goalie` rather than as
/// a parallel `Goalie` species. `qualified_for(season_type, gp)` carries
/// the 15/4 GP threshold (regular / playoff). The new shape drops
/// `games_played` — derive from `team_stints.iter().map(|s| s.gp).sum()`
/// or from the parent `SeasonStats.totals.gp`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GoalieSeasonStats {
    pub games_started: u32,
    pub wins: u32,
    pub losses: u32,
    #[serde(default)]
    pub ot_losses: Option<u32>,
    #[serde(default)]
    pub ties: Option<u32>,
    pub shots_against: u32,
    pub goals_against: u32,
    pub saves: u32,
    #[serde(default)]
    pub save_pct: Option<f32>,
    #[serde(default)]
    pub goals_against_average: Option<f32>,
    pub shutouts: u32,
    /// Total time on ice in seconds. Suffix is mandatory — matches
    /// `StatTotals.toi_per_game_sec` so no caller has to remember which
    /// goalie field is in seconds vs minutes.
    pub time_on_ice_sec: u32,
}

impl GoalieSeasonStats {
    /// True iff this goalie cleared the season-type-aware GP minimum.
    /// 15 GP regular season; 4 GP playoff (a Cup-final losing starter
    /// still qualifies). `gp` is passed in by the caller from
    /// `SeasonStats.totals.gp` so the threshold tracks actual games
    /// dressed, not just games started.
    pub fn qualified_for(&self, season_type: SeasonType, gp: u32) -> bool {
        let min = match season_type {
            SeasonType::Regular => 15,
            SeasonType::Playoff => 4,
        };
        gp >= min
    }
}

// ─── Phase Lindsay L.1.1 — Tier-1 typed substructs ─────────────────────────
//
// Each of the five substructs below is per-(player_id, season, season_type),
// per DI-09. They populate from a SEPARATE per-report file under
// `~/.icelines/snapshots/<season>/<season_type>/<filename>` (see Tier-1
// file format in design/specs/stat-catalog.md v0.4 §"Tier-1 file format").
// `None` means the loader hasn't fetched the corresponding report for this
// window — NOT a zero. Per AI-05 + DI-09, downstream code distinguishes
// "no data" from "real zero" via the Option layer.
//
// Per-row nullable fields use `Option<u32>` / `Option<f64>` because the API
// nulls them in older seasons (pre-2005 realtime, pre-2007 advanced). Per-60
// rates use `f32`/`f64` because they're already pre-divided at the source.

/// Skater time-on-ice splits, per (player, season, season_type).
/// Sourced from `/skater/timeonice`. All `*_sec` fields are integer seconds
/// (mandatory suffix per the Hart convention; `time_on_ice_per_shift_sec`
/// can be < 60). Pre-1997 league data nulls TOI splits; treat absent file
/// as `None`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TimeOnIceStats {
    pub time_on_ice_sec: u32,
    pub time_on_ice_per_game_sec: u32,
    pub ev_time_on_ice_sec: u32,
    pub ev_time_on_ice_per_game_sec: u32,
    pub pp_time_on_ice_sec: u32,
    pub pp_time_on_ice_per_game_sec: u32,
    pub sh_time_on_ice_sec: u32,
    pub sh_time_on_ice_per_game_sec: u32,
    /// OT TOI is per-game-aggregated by the API, NOT a separate per-game
    /// figure. Older seasons null this out (no league-tracked OT TOI
    /// before the 2005-06 OT format change).
    #[serde(default)]
    pub ot_time_on_ice_sec: Option<u32>,
    pub shifts: u32,
    /// Float — `0.20` = 1 shift every 5 games. Source-rounded to 2dp.
    pub shifts_per_game: f32,
    /// Float — average shift length in seconds. Source-rounded to 1dp.
    pub time_on_ice_per_shift_sec: f32,
}

/// Skater on-ice goals at each strength + EV deployment TOI.
/// Sourced from `/skater/goalsForAgainst`.
///
/// **DI-11 caveat**: every field on this struct is last-stint-only —
/// summing across stints in a mid-season trade is wrong-data. The
/// `OnIceGoals` `StatCategory` arm in the Lindsay catalog returns
/// `None` from `read()` when `view.was_traded_in_window() == true`.
/// `ev_time_on_ice_per_game_sec` is the exception: per the v0.4
/// recategorization (SCOUT-R2 L2-F3) it lives in `TimeOnIce` category
/// in the catalog and DOES sum correctly across stints — but it's still
/// SOURCED from this endpoint, hence its presence here.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GoalsForAgainstStats {
    pub ev_goals_for: u32,
    pub ev_goals_against: u32,
    /// EV goal-share — `ev_goals_for / (ev_goals_for + ev_goals_against)`.
    /// API-published; we don't recompute (faithfulness over derivation).
    #[serde(default)]
    pub ev_goals_for_pct: Option<f32>,
    pub pp_goals_for: u32,
    pub pp_goals_against: u32,
    pub sh_goals_for: u32,
    pub sh_goals_against: u32,
    pub even_strength_goal_difference: i32,
    /// Lives in this struct because the endpoint emits it; lives in the
    /// `TimeOnIce` category in the Lindsay catalog because it's
    /// hockey-domain a deployment stat (SCOUT-R2 L2-F3).
    pub ev_time_on_ice_per_game_sec: u32,
    /// API-derived "offensive points" tally (G + A weighted toward
    /// production at strengths the player was deployed for). Optional
    /// because it's null on older API rows.
    #[serde(default)]
    pub offensive_points: Option<u32>,
    #[serde(default)]
    pub defensive_points: Option<u32>,
}

/// Goalie advanced stats — Quality Starts, Regulation W/L, Complete-Game %.
/// Sourced from `/goalie/advanced`.
///
/// **Quality Start** (Brodeur metric): SV% ≥ league-average for the start,
/// roughly SV% ≥ .913 in modern eras OR ≤ 3 GA on ≥ 20 SA outing. The
/// API publishes the count + percentage; we don't recompute.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GoalieAdvancedStats {
    pub quality_starts: u32,
    /// Float — `0.500` = 50% quality-start rate. Optional because the
    /// API nulls it for goalies with 0 starts in the window.
    #[serde(default)]
    pub quality_starts_pct: Option<f32>,
    pub regulation_wins: u32,
    pub regulation_losses: u32,
    pub complete_games: u32,
    pub incomplete_games: u32,
    /// Float — share of starts the goalie finished without being pulled.
    #[serde(default)]
    pub complete_game_pct: Option<f32>,
    /// Float — shots faced per 60 minutes. Per-60 rate, source-rounded.
    #[serde(default)]
    pub shots_against_per_60: Option<f32>,
}

/// Goalie save splits by manpower strength.
/// Sourced from `/goalie/savesByStrength`. EV/PP/SH save% diverge for
/// most goalies — modern evaluation distinguishes a 5v5 anchor from a PK
/// specialist. `*_save_pct` is `Option<f32>` because the API nulls it
/// when shots-against at that strength is zero.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GoalieSavesByStrengthStats {
    pub ev_saves: u32,
    pub ev_shots_against: u32,
    pub ev_goals_against: u32,
    #[serde(default)]
    pub ev_save_pct: Option<f32>,
    pub pp_saves: u32,
    pub pp_shots_against: u32,
    pub pp_goals_against: u32,
    /// **PP save% — saves while the goalie's team is shorthanded
    /// (opponent on PP).** Mirrors the API's `ppSavePercentage`. High
    /// variance because of small sample sizes. Often null for backups
    /// with no PK exposure (which is rare but happens).
    #[serde(default)]
    pub pp_save_pct: Option<f32>,
    pub sh_saves: u32,
    pub sh_shots_against: u32,
    pub sh_goals_against: u32,
    /// **SH save% — saves while the goalie's team is on the PP**
    /// (opponent shorthanded). Rare situation; often null for goalies
    /// who never see PP-against shots.
    #[serde(default)]
    pub sh_save_pct: Option<f32>,
}

/// Goalie biographical fields, per-window.
/// Sourced from `/goalie/bios` — the dedicated goalie identity endpoint.
/// Pre-Lindsay used `/skater/bios` as a fallback for goalie identity, which
/// produced wrong-shape fields (no goalie position context, missing
/// `firstSeasonForGameType` in goalie semantics). The Lindsay loader
/// switches the goalie identity path to read this struct and uses it to
/// populate `PlayerIdentity` for goalie rows.
///
/// Fields are mostly identity-stable, but `current_team_abbrev` and
/// `first_season_for_game_type` ARE per-window (a goalie's "current team"
/// in the 2018-19 window is not the same as in 2024-25). Hence the
/// per-window placement on `SeasonStats` rather than as a single-shot on
/// `PlayerIdentity`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GoalieBios {
    pub birth_city: Option<String>,
    pub birth_country_code: Option<String>,
    pub birth_date: Option<String>,
    pub current_team_abbrev: Option<String>,
    /// Draft order — string in the API ("103" not 103) because pre-1979
    /// draft is encoded as "Undrafted" or similar. Stays string here;
    /// consumers that need a numeric value parse on read.
    pub draft_overall: Option<String>,
    pub draft_round: Option<String>,
    pub draft_year: Option<String>,
    /// First season the goalie appeared in this `gameTypeId`. NOT
    /// "rookie season overall" — it's per (gameTypeId, league-tracking
    /// availability). Differs from the skater/bios semantic; loader has
    /// an explicit field-mapping table to keep the goalie path correct.
    pub first_season_for_game_type: Option<u32>,
    pub height_in_centimeters: Option<u32>,
    pub height_in_inches: Option<u32>,
    pub nationality_code: Option<String>,
    /// Goalie catches L/R. Pre-Lindsay this was sourced from
    /// `skater/bios.shootsCatches` — same field name, different
    /// semantic (skater shoots, goalie catches).
    pub shoots_catches: Option<String>,
    pub weight_in_pounds: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeasonStats {
    pub player_id: PlayerId,
    pub season: Season,
    pub season_type: SeasonType,

    /// Per-season fact: position can shift across seasons (Marchand
    /// 2017-18 C → 2018-19 LW; emergency-backup-goalie scenarios).
    pub position: Position,

    /// Per-season fact: sweater can change across teams.
    #[serde(default)]
    pub sweater_number: Option<u32>,

    /// One stint per team played for this season+type. `len() >= 1`.
    /// Sorted chronologically by `started`; lexicographic-by-team
    /// tiebreak when both starteds are `None`. The builder enforces this.
    pub team_stints: Vec<TeamStint>,

    pub totals: StatTotals,

    /// Realtime stats (hits, blocks, takeaways, giveaways) when the
    /// realtime endpoint has been fetched. None during cold-start.
    #[serde(default)]
    pub realtime: Option<RealtimeStats>,

    /// MoneyPuck advanced (xG, CF%, FF%, xGF%) when available.
    #[serde(default)]
    pub advanced: Option<AdvancedStats>,

    /// Populated when this player suited up as a goalie this season+type
    /// (matches the TAPE-revised "is_goalie is derived" policy).
    #[serde(default)]
    pub goalie: Option<GoalieSeasonStats>,

    // ── Phase Lindsay L.1.1 — Tier-1 typed substructs ──────────────────
    // Each is per (player_id, season, season_type). `None` means the
    // loader hasn't fetched the corresponding report for THIS window
    // (DI-09). Loader populates via `load_report_with_fallback<T>` at
    // `StatsRepository::load_window` time (DI-28 boundary).
    /// Skater TOI splits — sourced from `/skater/timeonice`.
    #[serde(default)]
    pub time_on_ice: Option<TimeOnIceStats>,

    /// Skater on-ice goals at each strength + EV deployment TOI —
    /// sourced from `/skater/goalsForAgainst`. Subject to DI-11
    /// (last-stint-only) when consumed via the catalog `OnIceGoals`
    /// category.
    #[serde(default)]
    pub goals_for_against: Option<GoalsForAgainstStats>,

    /// Goalie quality-starts / regulation-W/L / complete-game stats —
    /// sourced from `/goalie/advanced`. `None` on every skater row.
    #[serde(default)]
    pub goalie_advanced: Option<GoalieAdvancedStats>,

    /// Goalie save splits by manpower strength — sourced from
    /// `/goalie/savesByStrength`. `None` on every skater row.
    #[serde(default)]
    pub goalie_saves_by_strength: Option<GoalieSavesByStrengthStats>,

    /// Goalie biographical fields — sourced from `/goalie/bios`.
    /// `None` on every skater row. Lindsay-loader switches goalie
    /// identity-path source from `/skater/bios` (wrong shape) to here.
    #[serde(default)]
    pub goalie_bios: Option<GoalieBios>,
}

impl SeasonStats {
    /// True iff this row represents a goalie outing (matches
    /// `goalie.is_some()`). Hart's "is_goalie is per-row, derived"
    /// policy collapses through this accessor.
    pub fn is_goalie(&self) -> bool {
        self.goalie.is_some()
    }
}

/// Tagged projection — a points-per-82 figure for a regular season,
/// versus a per-game figure for a playoff series (where there's no 82).
/// FORGE: tagging prevents silent unit mixing in Phase S's accessor
/// pattern. JSON shape: `{"scale": "per_82" | "per_game", "value": f64}` —
/// flat, schema-friendly for export consumers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "scale", content = "value")]
pub enum Projection {
    #[serde(rename = "per_82")]
    Per82(f64),
    #[serde(rename = "per_game")]
    PerGame(f64),
}

impl Projection {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Per82(_) => "/82",
            Self::PerGame(_) => "/g",
        }
    }

    pub fn value(&self) -> f64 {
        match self {
            Self::Per82(v) | Self::PerGame(v) => *v,
        }
    }

    pub fn render(&self) -> String {
        match self {
            Self::Per82(v) => format!("{v:.1}/82"),
            Self::PerGame(v) => format!("{v:.2}/g"),
        }
    }
}

impl PaceScore {
    /// Points per game = raw_points / gp. Returns 0.0 if gp is 0
    /// (callers should also check `gp > 0` before relying on this).
    pub fn points_per_game(&self) -> f64 {
        if self.gp == 0 {
            0.0
        } else {
            self.raw_points as f64 / self.gp as f64
        }
    }

    /// Tagged projection for the given season type. Regular-season
    /// projection is per-82; playoff projection is per-game.
    pub fn projected_for(&self, season_type: SeasonType) -> Projection {
        match season_type {
            SeasonType::Regular => Projection::Per82(self.pace_82),
            SeasonType::Playoff => Projection::PerGame(self.points_per_game()),
        }
    }
}

/// Synthetic-date prefix used by the goalie loader and fixture builders
/// when real `started`/`ended` dates aren't available. Any string starting
/// with this prefix sorts BEFORE any ISO-8601 date `YYYY-MM-DD` for
/// `YYYY >= 1900`, so a stint with `started: Some("AAAA-01")` followed by
/// `Some("2024-04-22")` preserves the synthetic-first ordering through
/// `SeasonStatsBuilder::build()`'s sort.
///
/// Hart.4.1 v0.2: extracted to a const so the loader at
/// `icelines-fetch::stats_loader::build_goalie_season_stats` and the
/// `fixtures::*_trade*` builders share the invariant. Don't change this
/// value without auditing both call sites.
pub const SYNTHETIC_DATE_PREFIX: &str = "AAAA";

/// Builder for `SeasonStats`. The recommended construction path for the
/// loader in `icelines-fetch` and for fixtures in tests. Validates
/// invariants (`team_stints.len() >= 1`) and sorts stints into the
/// canonical order (by `started`, then by team-abbrev as tiebreak when
/// both `started` are `None`).
pub struct SeasonStatsBuilder {
    player_id: PlayerId,
    season: Season,
    season_type: SeasonType,
    position: Position,
    sweater_number: Option<u32>,
    team_stints: Vec<TeamStint>,
    totals: StatTotals,
    realtime: Option<RealtimeStats>,
    advanced: Option<AdvancedStats>,
    goalie: Option<GoalieSeasonStats>,
    time_on_ice: Option<TimeOnIceStats>,
    goals_for_against: Option<GoalsForAgainstStats>,
    goalie_advanced: Option<GoalieAdvancedStats>,
    goalie_saves_by_strength: Option<GoalieSavesByStrengthStats>,
    goalie_bios: Option<GoalieBios>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum SeasonStatsBuildError {
    #[error("SeasonStats requires at least one TeamStint")]
    MissingTeamStint,
}

impl SeasonStatsBuilder {
    pub fn new(
        player_id: PlayerId,
        season: Season,
        season_type: SeasonType,
        position: Position,
    ) -> Self {
        Self {
            player_id,
            season,
            season_type,
            position,
            sweater_number: None,
            team_stints: Vec::new(),
            totals: StatTotals::default(),
            realtime: None,
            advanced: None,
            goalie: None,
            time_on_ice: None,
            goals_for_against: None,
            goalie_advanced: None,
            goalie_saves_by_strength: None,
            goalie_bios: None,
        }
    }

    pub fn with_sweater_number(mut self, n: u32) -> Self {
        self.sweater_number = Some(n);
        self
    }

    /// Replace any previously-added stints with `stints`. Destructive
    /// on purpose (vs additive `add_team_stint`) — name reflects that.
    pub fn replace_team_stints(mut self, stints: Vec<TeamStint>) -> Self {
        self.team_stints = stints;
        self
    }

    pub fn add_team_stint(mut self, stint: TeamStint) -> Self {
        self.team_stints.push(stint);
        self
    }

    pub fn with_totals(mut self, totals: StatTotals) -> Self {
        self.totals = totals;
        self
    }

    pub fn with_realtime(mut self, r: RealtimeStats) -> Self {
        self.realtime = Some(r);
        self
    }

    pub fn with_advanced(mut self, a: AdvancedStats) -> Self {
        self.advanced = Some(a);
        self
    }

    pub fn with_goalie(mut self, g: GoalieSeasonStats) -> Self {
        self.goalie = Some(g);
        self
    }

    pub fn with_time_on_ice(mut self, t: TimeOnIceStats) -> Self {
        self.time_on_ice = Some(t);
        self
    }

    pub fn with_goals_for_against(mut self, g: GoalsForAgainstStats) -> Self {
        self.goals_for_against = Some(g);
        self
    }

    pub fn with_goalie_advanced(mut self, g: GoalieAdvancedStats) -> Self {
        self.goalie_advanced = Some(g);
        self
    }

    pub fn with_goalie_saves_by_strength(mut self, g: GoalieSavesByStrengthStats) -> Self {
        self.goalie_saves_by_strength = Some(g);
        self
    }

    pub fn with_goalie_bios(mut self, b: GoalieBios) -> Self {
        self.goalie_bios = Some(b);
        self
    }

    /// Fallible finalize. Returns an error when the row violates
    /// construction invariants. Sorts stints into canonical order so
    /// consumers can rely on `team_stints.last()` for the most-recent
    /// team.
    pub fn try_build(mut self) -> Result<SeasonStats, SeasonStatsBuildError> {
        if self.team_stints.is_empty() {
            return Err(SeasonStatsBuildError::MissingTeamStint);
        }
        self.team_stints
            .sort_by(|a, b| match (a.started.as_ref(), b.started.as_ref()) {
                (Some(x), Some(y)) => x.cmp(y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.team.as_str().cmp(b.team.as_str()),
            });
        Ok(SeasonStats {
            player_id: self.player_id,
            season: self.season,
            season_type: self.season_type,
            position: self.position,
            sweater_number: self.sweater_number,
            team_stints: self.team_stints,
            totals: self.totals,
            realtime: self.realtime,
            advanced: self.advanced,
            goalie: self.goalie,
            time_on_ice: self.time_on_ice,
            goals_for_against: self.goals_for_against,
            goalie_advanced: self.goalie_advanced,
            goalie_saves_by_strength: self.goalie_saves_by_strength,
            goalie_bios: self.goalie_bios,
        })
    }

    /// Finalize for legacy/test call sites that already guarantee a
    /// stint. New production loader paths should prefer `try_build`.
    pub fn build(self) -> SeasonStats {
        self.try_build()
            .expect("SeasonStats requires at least one TeamStint")
    }
}

/// Compute the pace-projected score for a skater.
/// Returns None if GP is zero or below MIN_GP.
///
/// Formula: pace_82 = (goals + assists) / gp * 82
///          sort_key = pace_82 + goals_per_82 * 0.001 (goals as tiebreaker)
pub fn compute_pace_score(goals: u32, assists: u32, gp: u32) -> Option<PaceScore> {
    if gp < MIN_GP {
        return None;
    }
    let gp_f = gp as f64;
    // pace_82 = (goals + assists) / gp * 82
    let pace_82 = (goals + assists) as f64 / gp_f * 82.0;
    // goals_per_82 = goals / gp * 82
    let goals_per_82 = goals as f64 / gp_f * 82.0;

    Some(PaceScore {
        pace_82,
        goals_per_82,
        raw_points: goals + assists,
        gp,
    })
}
