//! Borrowed season-stat access independent of repository storage layout.
//!
//! This additive interface does not replace `SeasonStats`, `PlayerView::stats`,
//! repository ownership, or serialization. Implementors return coherent references
//! for one player/season/type and preserve every optional payload's missingness.
use crate::{
    identity::PlayerId,
    model::{Position, Season},
    season_stats::*,
    stats_repository::ReadPlayerView,
};

/// Read-only access to one coherent season row, without requiring `&SeasonStats`.
///
/// References borrow their owner; callers cannot retain them across mutation.
/// Implementors may resolve separately stored typed payloads lazily. No conversion,
/// allocation, width narrowing or fabricated whole-row reference is required.
/// PlayerView retains its identity-based id semantics; valid repository views have
/// the same id in their identity and season row. Core computations are shared
/// with the existing PlayerView methods and the stat catalog.
///
/// ```compile_fail
/// use icelines_core::{fixtures, SeasonStatsRead};
/// let mut row = fixtures::stats(1, 20252026, "EDM").build();
/// let read: &dyn SeasonStatsRead = &row;
/// let totals = read.totals();
/// row.totals.points += 1;
/// std::hint::black_box(totals.points);
/// ```
pub use icelines_query_contract::season_read::SeasonStatsRead;

pub(crate) use icelines_query_contract::season_read::SeasonStatsReadExt;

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
