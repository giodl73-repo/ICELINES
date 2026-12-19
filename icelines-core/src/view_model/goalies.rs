//! Repository adapter for the shared goalie leaderboard.

use icelines_query_contract::goalie_leaderboard::GoalieRepository;

use crate::model::Season;
use crate::season_stats::SeasonType;
use crate::stats_repository::StatsRepository;

pub use icelines_query_contract::goalie_leaderboard::{
    qualified_goalie_games, GoalieLeaderboardSort, GoalieRoleFilter, GoalieRoleSignal, GoalieRow,
    GoaliesView,
};

impl GoalieRepository for StatsRepository {
    fn has_window(&self, season: Season, season_type: SeasonType) -> bool {
        StatsRepository::has_window(self, season, season_type)
    }

    fn goalies(
        &self,
        season: Season,
        season_type: SeasonType,
    ) -> impl Iterator<Item = impl icelines_query_contract::player_read::PlayerReadSource> + '_
    {
        StatsRepository::goalies(self, season, season_type)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::model::Position;
    use crate::season_stats::{GoalieAdvancedStats, GoalieSeasonStats};
    use crate::stats_repository::StatsRepository;
    use icelines_domain_kit::metrics::MetricValue;

    fn goalie_repo() -> StatsRepository {
        let mut repo = StatsRepository::new();
        for (id, name, saves, save_pct) in [
            (2, "Later Id", 600, 0.910),
            (1, "Earlier Id", 600, 0.910),
            (3, "More Saves", 900, 0.900),
        ] {
            let normalized = crate::name::normalize_name(name);
            let identity = fixtures::identity(id).name(name, &normalized).build();
            let goalie_stats = GoalieSeasonStats {
                games_started: 20,
                wins: 10,
                losses: 8,
                ot_losses: Some(2),
                ties: None,
                shots_against: saves + 50,
                goals_against: 50,
                saves,
                save_pct: Some(save_pct),
                goals_against_average: Some(2.50),
                shutouts: 1,
                time_on_ice_sec: 20 * 3600,
            };
            let mut stats = fixtures::stats(id, 20242025, "WPG")
                .position(Position::Goalie)
                .goalie(goalie_stats)
                .goalie_advanced(GoalieAdvancedStats {
                    quality_starts: 12,
                    quality_starts_pct: Some(0.600),
                    regulation_wins: 8,
                    regulation_losses: 6,
                    complete_games: 18,
                    incomplete_games: 2,
                    complete_game_pct: Some(0.900),
                    shots_against_per_60: Some(31.5),
                })
                .build();
            stats.totals.gp = 20;
            repo.upsert_identity(identity).unwrap();
            repo.upsert_stats(stats).unwrap();
        }
        repo
    }

    #[test]
    fn goalie_leaderboard_sort_uses_uniform_id_tiebreak() {
        let repo = goalie_repo();
        let mut views: Vec<_> = repo
            .goalies(Season(20242025), SeasonType::Regular)
            .collect();

        views.sort_by(|a, b| GoalieLeaderboardSort::SavePct.compare_player_views(a, b));
        assert_eq!(views[0].identity.id.0, 1);
        assert_eq!(views[1].identity.id.0, 2);

        views.sort_by(|a, b| GoalieLeaderboardSort::Saves.compare_player_views(a, b));
        assert_eq!(views[0].identity.id.0, 3);
        assert_eq!(views[1].identity.id.0, 1);
        assert_eq!(views[2].identity.id.0, 2);
    }

    #[test]
    fn goalie_row_includes_advanced_workload_metrics() {
        let repo = goalie_repo();
        let view = GoaliesView::from_repository(&repo, Season(20242025), SeasonType::Regular);
        let row = &view.rows[0];

        assert_decimal_close(metric_decimal_value(row, "quality_start_pct"), 0.600);
        assert_decimal_close(metric_decimal_value(row, "shots_against_per_60"), 31.5);
    }

    fn metric_decimal_value(row: &GoalieRow, key: &str) -> Option<f64> {
        row.metrics.iter().find_map(|metric| {
            if metric.key.0 == key {
                match metric.value {
                    MetricValue::Decimal(value) => Some(value),
                    _ => None,
                }
            } else {
                None
            }
        })
    }

    fn assert_decimal_close(actual: Option<f64>, expected: f64) {
        let actual = actual.expect("metric should carry decimal value");
        assert!(
            (actual - expected).abs() < 0.0001,
            "expected {expected}, got {actual}"
        );
    }
}
