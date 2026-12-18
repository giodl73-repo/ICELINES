//! Borrowed access to season payloads independent of repository layout.

use icelines_domain_kit::{identity::PlayerId, teams::Position};

use crate::{season::Season, season_stats::*};

/// Read-only access to one coherent season row, without requiring `&SeasonStats`.
///
/// References borrow their owner; callers cannot retain them across mutation.
/// Implementors may resolve separately stored typed payloads lazily. No conversion,
/// allocation, width narrowing or fabricated whole-row reference is required.
/// PlayerView retains its identity-based id semantics; valid repository views have
/// the same id in their identity and season row. Core computations are shared
/// with the existing PlayerView methods and the stat catalog.
pub trait SeasonStatsRead {
    fn player_id(&self) -> PlayerId;
    fn season(&self) -> Season;
    fn season_type(&self) -> SeasonType;
    fn position(&self) -> Position;
    fn sweater_number(&self) -> Option<u32>;
    fn totals(&self) -> &StatTotals;
    fn team_stints(&self) -> &[TeamStint];
    fn realtime(&self) -> Option<&RealtimeStats>;
    fn advanced(&self) -> Option<&AdvancedStats>;
    fn goalie(&self) -> Option<&GoalieSeasonStats>;
    fn time_on_ice(&self) -> Option<&TimeOnIceStats>;
    fn goals_for_against(&self) -> Option<&GoalsForAgainstStats>;
    fn goalie_advanced(&self) -> Option<&GoalieAdvancedStats>;
    fn goalie_saves_by_strength(&self) -> Option<&GoalieSavesByStrengthStats>;
    fn goalie_bios(&self) -> Option<&GoalieBios>;
}

impl SeasonStatsRead for SeasonStats {
    fn player_id(&self) -> PlayerId {
        self.player_id
    }
    fn season(&self) -> Season {
        self.season
    }
    fn season_type(&self) -> SeasonType {
        self.season_type
    }
    fn position(&self) -> Position {
        self.position
    }
    fn sweater_number(&self) -> Option<u32> {
        self.sweater_number
    }
    fn totals(&self) -> &StatTotals {
        &self.totals
    }
    fn team_stints(&self) -> &[TeamStint] {
        &self.team_stints
    }
    fn realtime(&self) -> Option<&RealtimeStats> {
        self.realtime.as_ref()
    }
    fn advanced(&self) -> Option<&AdvancedStats> {
        self.advanced.as_ref()
    }
    fn goalie(&self) -> Option<&GoalieSeasonStats> {
        self.goalie.as_ref()
    }
    fn time_on_ice(&self) -> Option<&TimeOnIceStats> {
        self.time_on_ice.as_ref()
    }
    fn goals_for_against(&self) -> Option<&GoalsForAgainstStats> {
        self.goals_for_against.as_ref()
    }
    fn goalie_advanced(&self) -> Option<&GoalieAdvancedStats> {
        self.goalie_advanced.as_ref()
    }
    fn goalie_saves_by_strength(&self) -> Option<&GoalieSavesByStrengthStats> {
        self.goalie_saves_by_strength.as_ref()
    }
    fn goalie_bios(&self) -> Option<&GoalieBios> {
        self.goalie_bios.as_ref()
    }
}

impl<T: SeasonStatsRead + ?Sized> SeasonStatsRead for &T {
    fn player_id(&self) -> PlayerId {
        (**self).player_id()
    }
    fn season(&self) -> Season {
        (**self).season()
    }
    fn season_type(&self) -> SeasonType {
        (**self).season_type()
    }
    fn position(&self) -> Position {
        (**self).position()
    }
    fn sweater_number(&self) -> Option<u32> {
        (**self).sweater_number()
    }
    fn totals(&self) -> &StatTotals {
        (**self).totals()
    }
    fn team_stints(&self) -> &[TeamStint] {
        (**self).team_stints()
    }
    fn realtime(&self) -> Option<&RealtimeStats> {
        (**self).realtime()
    }
    fn advanced(&self) -> Option<&AdvancedStats> {
        (**self).advanced()
    }
    fn goalie(&self) -> Option<&GoalieSeasonStats> {
        (**self).goalie()
    }
    fn time_on_ice(&self) -> Option<&TimeOnIceStats> {
        (**self).time_on_ice()
    }
    fn goals_for_against(&self) -> Option<&GoalsForAgainstStats> {
        (**self).goals_for_against()
    }
    fn goalie_advanced(&self) -> Option<&GoalieAdvancedStats> {
        (**self).goalie_advanced()
    }
    fn goalie_saves_by_strength(&self) -> Option<&GoalieSavesByStrengthStats> {
        (**self).goalie_saves_by_strength()
    }
    fn goalie_bios(&self) -> Option<&GoalieBios> {
        (**self).goalie_bios()
    }
}
