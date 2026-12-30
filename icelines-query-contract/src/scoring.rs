//! Read-only scoring projections supplied by the server composition root.

use std::path::Path;

use crate::view_context::ViewContext;
use icelines_domain_kit::season::Season;

/// A successful empty read indicates that no scoring store has been installed.
pub type ScoringRead<T> = Result<Option<T>, String>;

pub trait ScoringReader: Send + Sync {
    type Game;
    type Team;
    type Player;
    type TeamOutlook;
    type ScheduleStatus;
    type Tonight;

    fn game(&self, root: &Path, context: ViewContext, game_id: u64) -> ScoringRead<Self::Game>;
    fn team(&self, root: &Path, context: ViewContext, team: &str) -> ScoringRead<Self::Team>;
    fn player(
        &self,
        root: &Path,
        context: ViewContext,
        player_id: u32,
        name: String,
    ) -> ScoringRead<Self::Player>;
    fn team_outlook(
        &self,
        root: &Path,
        context: ViewContext,
        team: &str,
    ) -> ScoringRead<Self::TeamOutlook>;
    fn schedule_remaining(
        &self,
        root: &Path,
        season: Season,
        team: &str,
    ) -> ScoringRead<(Option<u32>, Self::ScheduleStatus)>;
    fn tonight(
        &self,
        root: &Path,
        context: ViewContext,
        date: &str,
        favorite_teams: &[String],
        favorite_players: &[(String, Option<u32>)],
    ) -> ScoringRead<Self::Tonight>;
}
