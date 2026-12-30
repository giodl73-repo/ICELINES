//! Repository adapter for the shared skater leaderboard.

use icelines_query_contract::{
    player_read::PlayerReadSource, skater_leaderboard::SkaterLeaderboardRepository,
};

use crate::{model::Season, season_stats::SeasonType, stats_repository::StatsRepository};

pub use icelines_query_contract::skater_leaderboard::{LeaderKind, LeaderRow, LeadersView};

impl SkaterLeaderboardRepository for StatsRepository {
    fn has_window(&self, season: Season, season_type: SeasonType) -> bool {
        StatsRepository::has_window(self, season, season_type)
    }

    fn skaters(
        &self,
        season: Season,
        season_type: SeasonType,
    ) -> impl Iterator<Item = impl PlayerReadSource> + '_ {
        StatsRepository::skaters(self, season, season_type)
    }
}
