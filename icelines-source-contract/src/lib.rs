//! Decoded source records shared by IceLines parsers and normalization.
#![deny(unsafe_code)]

pub mod adapter;
pub mod ahl_hockeytech;
pub mod ahl_identity;
pub mod ahl_transactions;
pub mod bundled_artifact;
pub mod calendar;
pub mod capwages;
pub mod contracts_csv;
pub mod current_player_state;
pub mod date_range;
pub mod draft_pick_ownership;
pub mod draft_pick_ownership_csv;
pub mod draft_picks;
pub mod espn_transactions;
pub mod fragment;
pub mod game_boxscore;
pub mod game_outcome;
pub mod gamecenter;
pub mod gamecenter_scoring;
pub mod goal_analysis;
pub mod identity_review;
pub mod moneypuck;
pub mod moneypuck_csv;
pub mod moneypuck_goalie_game;
pub mod moneypuck_team_game;
pub mod moneypuck_line_game;
pub mod moneypuck_skater_game;
pub mod official_identity_candidates;
pub mod playoff_bracket;
pub mod playoffs_bundle;
pub mod player_awards;
pub mod player_landing;
pub mod position_boxscore;
pub mod prospect_live;
pub mod prospect_population;
pub mod prospect_review;
pub mod rinkcraft_achievements;
pub mod rinkcraft_defending_context;
pub mod rinkcraft_deployment;
pub mod rinkcraft_edge;
pub mod rinkcraft_goalie_events;
pub mod rinkcraft_pressure;
pub mod rinkcraft_shot_inputs;
pub mod rinkcraft_skater_context;
pub mod rinkcraft_stat_inputs;
pub mod rinkcraft_unit_links;
pub mod schedule;
pub mod schema;
pub mod series_momentum;
pub mod shift_chart;
pub mod identity_review_workboard;
pub mod source_facts;
pub mod standings;
pub mod teams;
pub mod yahoo_eligibility;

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

pub use icelines_domain_kit::source_records::{
    GoalieStats, MoneyPuckStats, SkaterBio, SkaterRealtime, SkaterStats, SkaterTimeOnIce,
};

impl Tier1Row for SkaterTimeOnIce {
    fn season_id(&self) -> Option<u32> {
        self.season_id
    }
}

pub mod transaction_normalization;
pub mod transactions;
