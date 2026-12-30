use icelines_domain_kit::teams::{Position, TeamAbbr};

use crate::identity::PlayerIdentity;
use crate::player_contract::PlayerContract;
use crate::season::Season;
use crate::season_read::SeasonStatsRead;
use crate::season_stats::*;
use icelines_domain_kit::identity::PlayerId;

/// Borrowed projection over `(PlayerIdentity, SeasonStats, PlayerContract?)`.
/// Render code never sees raw structs — accesses go through these
/// accessors. Lifetime is render-frame-scoped: a `PlayerView` MUST NOT
/// outlive a frame, and MUST NOT be a field of any struct whose lifetime
/// exceeds one render pass. (Hart.0 surveyed for current Player-storage
/// patterns; none port to view-storage.)
#[derive(Debug, Clone, Copy)]
pub struct ReadPlayerView<'a, R: SeasonStatsRead> {
    pub identity: &'a PlayerIdentity,
    pub stats: R,
    pub contract: Option<&'a PlayerContract>,
}

/// Existing concrete-reference view. The alias fixes the field type even for
/// unannotated struct literals, preserving mutable/Box/Arc deref coercions.
pub type PlayerView<'a> = ReadPlayerView<'a, &'a SeasonStats>;

impl<'a> From<&PlayerView<'a>> for crate::player_read::PlayerRead<'a> {
    fn from(view: &PlayerView<'a>) -> Self {
        Self {
            identity: view.identity,
            stats: view.stats,
            contract: view.contract,
        }
    }
}

impl<R: SeasonStatsRead> crate::player_read::PlayerReadSource for ReadPlayerView<'_, R> {
    type Stats = R;

    fn player_read(&self) -> crate::player_read::PlayerRead<'_, R> {
        crate::player_read::PlayerRead {
            identity: self.identity,
            stats: &self.stats,
            contract: self.contract,
        }
    }
}

impl<R: SeasonStatsRead> crate::points::PlayerPoints for ReadPlayerView<'_, R> {
    fn points_by_situation(&self) -> crate::points::SituationPoints {
        let totals = self.stats.totals();
        crate::points::SituationPoints {
            total: self.points(),
            power_play: totals.pp_points,
            shorthanded: totals.sh_points,
        }
    }
}

impl<R: SeasonStatsRead> ReadPlayerView<'_, R> {
    pub fn id(&self) -> PlayerId {
        self.identity.id
    }

    pub fn full_name(&self) -> &str {
        &self.identity.full_name
    }

    pub fn name_normalized(&self) -> &str {
        &self.identity.name_normalized
    }

    /// Per-season position. Marchand C→LW round-trips correctly because
    /// position is per-season-fact (TAPE).
    pub fn position(&self) -> Position {
        self.stats.position()
    }

    /// The (season, season_type) window this view was drawn from.
    /// Hart.6.6 — used by `cross_team` aggregation guards to assert
    /// type-homogeneity across an input slice.
    pub fn season(&self) -> Season {
        self.stats.season()
    }

    /// The season-type half of the view's window (Regular | Playoff).
    pub fn season_type(&self) -> SeasonType {
        self.stats.season_type()
    }

    pub fn sweater_number(&self) -> Option<u32> {
        self.stats.sweater_number()
    }

    /// Last-stint team — "current home" semantics matching today's UI.
    pub fn team(&self) -> Option<&TeamAbbr> {
        self.stats.team_stints().last().map(|s| &s.team)
    }

    /// Render-side helper — always returns a string. Empty stints
    /// (impossible per the builder invariant but defensive) → em-dash.
    pub fn team_display(&self) -> &str {
        self.team().map(|t| t.0.as_str()).unwrap_or("—")
    }

    /// True iff this player suited up for more than one team in this
    /// (season, type). Drives the "trade banner" decision in the player
    /// card (GLASS).
    pub fn was_traded_in_window(&self) -> bool {
        crate::season_read::SeasonStatsReadExt::was_traded_in_window(self)
    }

    pub fn goals(&self) -> u32 {
        crate::season_read::SeasonStatsReadExt::goals(self)
    }
    pub fn assists(&self) -> u32 {
        crate::season_read::SeasonStatsReadExt::assists(self)
    }
    pub fn points(&self) -> u32 {
        crate::season_read::SeasonStatsReadExt::points(self)
    }
    pub fn gp(&self) -> u32 {
        crate::season_read::SeasonStatsReadExt::gp(self)
    }
    pub fn plus_minus(&self) -> i32 {
        self.stats.totals().plus_minus
    }
    pub fn shots(&self) -> u32 {
        crate::season_read::SeasonStatsReadExt::shots(self)
    }

    pub fn pace_score(&self) -> Option<&PaceScore> {
        crate::season_read::SeasonStatsReadExt::pace_score(self)
    }

    pub fn is_goalie(&self) -> bool {
        crate::season_read::SeasonStatsReadExt::is_goalie(self)
    }

    // WIRE: realtime/advanced read through Option-at-leaf accessors,
    // never `.unwrap()`. None during cold-start / partial fetch.

    pub fn hits(&self) -> Option<u32> {
        crate::season_read::SeasonStatsReadExt::hits(self)
    }
    pub fn blocked_shots(&self) -> Option<u32> {
        crate::season_read::SeasonStatsReadExt::blocked_shots(self)
    }
    pub fn takeaways(&self) -> Option<u32> {
        crate::season_read::SeasonStatsReadExt::takeaways(self)
    }
    pub fn giveaways(&self) -> Option<u32> {
        crate::season_read::SeasonStatsReadExt::giveaways(self)
    }

    pub fn xg(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::xg(self)
    }
    pub fn xg_per_60(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::xg_per_60(self)
    }
    pub fn cf_pct(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::cf_pct(self)
    }
    pub fn ff_pct(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::ff_pct(self)
    }
    pub fn on_ice_xg_for(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::on_ice_xg_for(self)
    }
    pub fn on_ice_xg_against(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::on_ice_xg_against(self)
    }
    pub fn xgf_pct(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::xgf_pct(self)
    }

    // ── Contract accessors (Hart.3) ────────────────────────────────────────
    //
    // None during cold-start / when the loader didn't fetch contracts.
    // The current NHL landing API does not populate these fields; values
    // are typically None even when a contract row exists.

    pub fn contract_expiry_year(&self) -> Option<u16> {
        self.contract.and_then(|c| c.expiry_year)
    }
    pub fn contract_valuation_season(&self) -> Option<&str> {
        self.contract.and_then(|c| c.valuation_season.as_deref())
    }
    pub fn contract_expiry_type(&self) -> Option<&str> {
        self.contract.and_then(|c| c.expiry_type.as_deref())
    }
    pub fn contract_salary(&self) -> Option<u64> {
        self.contract.and_then(|c| c.salary)
    }
    pub fn contract_cap_hit(&self) -> Option<u64> {
        self.contract.and_then(|c| c.cap_hit)
    }
    pub fn contract_aav(&self) -> Option<u64> {
        self.contract.and_then(|c| c.aav)
    }
    pub fn contract_source(&self) -> Option<&str> {
        self.contract.and_then(|c| c.source.as_deref())
    }
    pub fn contract_source_url(&self) -> Option<&str> {
        self.contract.and_then(|c| c.source_url.as_deref())
    }

    // ── Hart.5b2 prep — derived helpers matching legacy Player methods ──
    //
    // These are added so the Hart.5b2 consumer refactor becomes a
    // mechanical rename (`p.foo()` → `view.foo()`) rather than per-site
    // re-derivation. Semantics match the legacy Player impl in model.rs.

    /// True iff this player's stats include a pace_score (legacy
    /// `Player::is_rankable`).
    pub fn is_rankable(&self) -> bool {
        self.pace_score().is_some()
    }

    /// Power-play assists = pp_points - pp_goals.
    pub fn pp_assists(&self) -> u32 {
        crate::season_read::SeasonStatsReadExt::pp_assists(self)
    }

    /// Per-82 power-play points. None when gp == 0.
    pub fn pp_points_per_82(&self) -> Option<f64> {
        let gp = self.gp();
        if gp == 0 {
            None
        } else {
            Some(self.stats.totals().pp_points as f64 / gp as f64 * 82.0)
        }
    }

    pub fn pp_goals_per_82(&self) -> Option<f64> {
        let gp = self.gp();
        if gp == 0 {
            None
        } else {
            Some(self.stats.totals().pp_goals as f64 / gp as f64 * 82.0)
        }
    }

    pub fn sh_goals_per_82(&self) -> Option<f64> {
        let gp = self.gp();
        if gp == 0 {
            None
        } else {
            Some(self.stats.totals().sh_goals as f64 / gp as f64 * 82.0)
        }
    }

    pub fn gwg_per_82(&self) -> Option<f64> {
        let gp = self.gp();
        if gp == 0 {
            None
        } else {
            Some(self.stats.totals().gwg as f64 / gp as f64 * 82.0)
        }
    }

    pub fn shots_per_82(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::shots_per_82(self)
    }

    pub fn hits_per_82(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::hits_per_82(self)
    }

    pub fn blocked_shots_per_82(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::blocked_shots_per_82(self)
    }

    /// TOI per game formatted as "MM:SS", or None if unavailable.
    pub fn toi_mmss(&self) -> Option<String> {
        let sec = self.stats.totals().toi_per_game_sec?;
        Some(format!("{:02}:{:02}", sec / 60, sec % 60))
    }

    /// Pace-projected points — convenience accessor for the
    /// most-common rank/sort key.
    pub fn pace_82(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::pace_82(self)
    }

    pub fn goals_per_82(&self) -> Option<f64> {
        crate::season_read::SeasonStatsReadExt::goals_per_82(self)
    }

    /// Sort key for pace-based leaderboards. Mirrors
    /// `PaceScore::sort_key` for views without a pace score
    /// (returns 0.0 — sort places them last).
    pub fn pace_sort_key(&self) -> f64 {
        crate::season_read::SeasonStatsReadExt::pace_sort_key(self)
    }

    // ── Phase Lindsay L.2.6 — catalog-routed accessors ──────────────────────
    //
    // Per spec §"Open questions resolved" (OQ#4): the StatId catalog is
    // the source of truth for derived/computed stats. PlayerView keeps
    // legacy direct-compute methods (above) AND adds catalog-routed
    // wrappers below as proof of the new pattern. Future migrations
    // (L.3+) replace direct-compute call sites with these wrappers so
    // every consumer reads through the same gate (DI-11 trade-window,
    // MIN_GP guard, era applicability). For L.2.6 the legacy methods
    // remain to avoid touching every call site in one phase.

    /// Catalog-routed `PointsPerGame`. Inherits MIN_GP guard from
    /// `StatId::PointsPerGame.read_from(self)`. Returns `None` for
    /// `gp < MIN_GP` (10).
    pub fn points_per_game_via_catalog(&self) -> Option<f64> {
        crate::stats_catalog::StatId::PointsPerGame.read_from(self)
    }

    /// Catalog-routed `TotalToiPerGame`. Reads from `time_on_ice`
    /// substruct first; falls back to `totals.toi_per_game_sec`.
    /// Returns `None` when neither is present.
    pub fn toi_per_game_sec_via_catalog(&self) -> Option<f64> {
        crate::stats_catalog::StatId::TotalToiPerGame.read_from(self)
    }

    /// Catalog-routed `EvenStrengthGoalDifference`. Inherits the
    /// DI-11 trade-window guard — returns `None` for views with
    /// multi-stint history (the OnIceGoals category short-circuits
    /// at the top of `read()`). Useful for "team-stable" leaderboards.
    pub fn ev_goal_diff_via_catalog(&self) -> Option<f64> {
        crate::stats_catalog::StatId::EvenStrengthGoalDifference.read_from(self)
    }
}

impl<R: SeasonStatsRead> SeasonStatsRead for ReadPlayerView<'_, R> {
    fn player_id(&self) -> PlayerId {
        self.identity.id
    }
    fn season(&self) -> Season {
        self.stats.season()
    }
    fn season_type(&self) -> SeasonType {
        self.stats.season_type()
    }
    fn position(&self) -> Position {
        self.stats.position()
    }
    fn sweater_number(&self) -> Option<u32> {
        self.stats.sweater_number()
    }
    fn totals(&self) -> &StatTotals {
        self.stats.totals()
    }
    fn team_stints(&self) -> &[TeamStint] {
        self.stats.team_stints()
    }
    fn realtime(&self) -> Option<&RealtimeStats> {
        self.stats.realtime()
    }
    fn advanced(&self) -> Option<&AdvancedStats> {
        self.stats.advanced()
    }
    fn goalie(&self) -> Option<&GoalieSeasonStats> {
        self.stats.goalie()
    }
    fn time_on_ice(&self) -> Option<&TimeOnIceStats> {
        self.stats.time_on_ice()
    }
    fn goals_for_against(&self) -> Option<&GoalsForAgainstStats> {
        self.stats.goals_for_against()
    }
    fn goalie_advanced(&self) -> Option<&GoalieAdvancedStats> {
        self.stats.goalie_advanced()
    }
    fn goalie_saves_by_strength(&self) -> Option<&GoalieSavesByStrengthStats> {
        self.stats.goalie_saves_by_strength()
    }
    fn goalie_bios(&self) -> Option<&GoalieBios> {
        self.stats.goalie_bios()
    }
}


/// Borrowed player rows from one loaded league window.
pub trait LeaguePlayerRepository {
    fn league_views(
        &self,
        season: Season,
        season_type: SeasonType,
    ) -> impl Iterator<Item = PlayerView<'_>> + '_;
}
