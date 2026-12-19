//! Repository adapter for the shared player card projection.

use icelines_query_contract::player_card::PlayerCardRepository;

use crate::{
    identity::{PlayerId, PlayerIdentity},
    model::Season,
    season_stats::{SeasonStats, SeasonType},
    stats_repository::StatsRepository,
};

pub use icelines_query_contract::player_card::{
    PlayerCardView, PlayerCareerSummary, PlayerPreNhlCareerRow, PlayerSeasonSummary,
};

impl PlayerCardRepository for StatsRepository {
    fn identity(&self, id: PlayerId) -> Option<&PlayerIdentity> {
        StatsRepository::identity(self, id)
    }

    fn has_window(&self, season: Season, season_type: SeasonType) -> bool {
        StatsRepository::has_window(self, season, season_type)
    }

    fn active_stats(
        &self,
        id: PlayerId,
        season: Season,
        season_type: SeasonType,
    ) -> Option<&SeasonStats> {
        self.view(id, season, season_type).map(|view| view.stats)
    }

    fn career_all(&self, id: PlayerId) -> Option<impl Iterator<Item = &SeasonStats> + '_> {
        StatsRepository::career_all(self, id)
    }
}
