//! Repository adapter for the shared player scoring pace projection.

use icelines_query_contract::scoring_pace::{PlayerScoringPaceInput, PlayerScoringPaceSource};

use crate::stats_repository::PlayerView;
use crate::view_model::ViewWindow;

pub use icelines_query_contract::scoring_pace::{
    PlayerScoringPaceMetric, PlayerScoringPaceRow, PlayerScoringPaceSampleStatus,
    PlayerScoringPaceView,
};

impl PlayerScoringPaceSource for PlayerView<'_> {
    fn scoring_pace_input(&self) -> PlayerScoringPaceInput {
        PlayerScoringPaceInput {
            player_id: self.id().0,
            player_name: self.full_name().to_string(),
            team: self.team_display().to_string(),
            position: self.position().abbreviation().to_string(),
            games_played: self.gp(),
            goals: self.goals(),
            points: self.points(),
            shots: self.shots(),
        }
    }

    fn scoring_pace_window(&self) -> ViewWindow {
        ViewWindow::new(self.season(), self.season_type())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::identity::PlayerId;
    use crate::model::{PaceScore, Position, Season, TeamAbbr};
    use crate::season_stats::{SeasonStatsBuilder, SeasonType, StatTotals, TeamStint, MIN_GP};
    use crate::view_model::ViewContext;

    #[test]
    fn l0_player_scoring_pace_known_goal_value_and_finish() {
        let view = fixture_view(40, 20, 15, 35, 100, Some(42));
        let goals = row(&view, PlayerScoringPaceMetric::Goals);

        assert_close(goals.pace_82, 41.0);
        assert_close(goals.projected_finish, 41.0);
        assert!(goals.confidence_low.is_some());
        assert!(goals.confidence_high.is_some());
        assert!(goals.confidence_low.unwrap() < goals.projected_finish.unwrap());
        assert!(goals.confidence_high.unwrap() > goals.projected_finish.unwrap());
        assert_close(goals.per_game, 0.5);
        assert_eq!(goals.sample_status, PlayerScoringPaceSampleStatus::Eligible);
        assert_close(view.shot_pct, 0.2);
    }

    #[test]
    fn l0_player_scoring_pace_points_and_shots_rows_use_same_contract() {
        let view = fixture_view(40, 20, 30, 50, 120, Some(42));
        let points = row(&view, PlayerScoringPaceMetric::Points);
        let shots = row(&view, PlayerScoringPaceMetric::Shots);

        assert_close(points.pace_82, 102.5);
        assert_close(shots.pace_82, 246.0);
        assert_close(points.projected_finish, 102.5);
        assert_close(shots.projected_finish, 246.0);
    }

    #[test]
    fn l0_player_scoring_pace_below_threshold_nulls_rates() {
        let view = fixture_view(9, 3, 3, 6, 30, Some(73));

        assert_eq!(
            view.sample_status,
            PlayerScoringPaceSampleStatus::BelowThreshold
        );
        for row in &view.rows {
            assert_eq!(
                row.sample_status,
                PlayerScoringPaceSampleStatus::BelowThreshold
            );
            assert_eq!(row.per_game, None);
            assert_eq!(row.pace_82, None);
            assert_eq!(row.projected_finish, None);
            assert_eq!(row.confidence_low, None);
            assert_eq!(row.confidence_high, None);
        }
    }

    #[test]
    fn l0_player_scoring_pace_exact_min_gp_is_eligible() {
        let view = fixture_view(10, 3, 5, 8, 40, Some(72));
        let goals = row(&view, PlayerScoringPaceMetric::Goals);

        assert_eq!(view.sample_status, PlayerScoringPaceSampleStatus::Eligible);
        assert_close(goals.pace_82, 24.6);
    }

    #[test]
    fn l0_player_scoring_pace_zero_gp_nulls_rates_without_dividing() {
        let view = fixture_view(0, 0, 0, 0, 0, Some(82));

        assert_eq!(view.sample_status, PlayerScoringPaceSampleStatus::ZeroGames);
        for row in &view.rows {
            assert_eq!(row.per_game, None);
            assert_eq!(row.pace_82, None);
            assert_eq!(row.projected_finish, None);
            assert_eq!(row.confidence_low, None);
            assert_eq!(row.confidence_high, None);
        }
        assert_eq!(view.shot_pct, None);
    }

    #[test]
    fn l0_player_scoring_pace_missing_remaining_keeps_pace_but_nulls_finish() {
        let view = fixture_view(40, 20, 15, 35, 100, None);
        let goals = row(&view, PlayerScoringPaceMetric::Goals);

        assert_close(goals.pace_82, 41.0);
        assert_eq!(goals.projected_finish, None);
        assert_eq!(goals.confidence_low, None);
        assert_eq!(goals.confidence_high, None);
        assert_eq!(goals.remaining_games, None);
    }

    #[test]
    fn l0_player_scoring_pace_confidence_band_widens_for_small_samples() {
        let high_gp = fixture_view(60, 30, 30, 60, 180, Some(22));
        let low_gp = fixture_view(10, 5, 5, 10, 30, Some(72));
        let high = row(&high_gp, PlayerScoringPaceMetric::Points);
        let low = row(&low_gp, PlayerScoringPaceMetric::Points);

        assert!(
            band_width(low) > band_width(high),
            "low-sample projection should carry wider confidence band"
        );
    }

    #[test]
    fn l0_player_scoring_pace_zero_shots_has_no_conversion() {
        let view = fixture_view(40, 0, 10, 10, 0, Some(42));
        let shots = row(&view, PlayerScoringPaceMetric::Shots);

        assert_eq!(view.shot_pct, None);
        assert_close(shots.pace_82, 0.0);
    }

    fn fixture_view(
        gp: u32,
        goals: u32,
        assists: u32,
        points: u32,
        shots: u32,
        remaining_games: Option<u32>,
    ) -> PlayerScoringPaceView {
        let player_id = PlayerId(8478402);
        let identity = fixtures::identity(player_id.0).build();
        let stats = SeasonStatsBuilder::new(
            player_id,
            Season(20252026),
            SeasonType::Regular,
            Position::Center,
        )
        .add_team_stint(TeamStint {
            team: TeamAbbr("EDM".to_string()),
            started: Some("2025-10-07".to_string()),
            ended: None,
            gp,
            goals,
            assists,
            points,
            goalie: None,
        })
        .with_totals(StatTotals {
            gp,
            goals,
            assists,
            points,
            shots,
            shooting_pct: (shots > 0).then_some(goals as f32 / shots as f32),
            pace_score: (gp >= MIN_GP).then(|| PaceScore {
                pace_82: points as f64 / gp as f64 * 82.0,
                goals_per_82: goals as f64 / gp as f64 * 82.0,
                raw_points: points,
                gp,
            }),
            ..Default::default()
        })
        .build();
        let repo = fixtures::test_repo_with(identity, stats);
        let player = repo
            .view(player_id, Season(20252026), SeasonType::Regular)
            .expect("fixture player view");
        PlayerScoringPaceView::from_player(
            ViewContext::new(ViewWindow::new(Season(20252026), SeasonType::Regular)),
            &player,
            remaining_games,
        )
    }

    fn row(view: &PlayerScoringPaceView, metric: PlayerScoringPaceMetric) -> &PlayerScoringPaceRow {
        view.rows
            .iter()
            .find(|row| row.metric == metric)
            .expect("metric row")
    }

    fn assert_close(actual: Option<f64>, expected: f64) {
        let actual = actual.expect("value present");
        assert!(
            (actual - expected).abs() < 0.001,
            "expected {expected}, got {actual}"
        );
    }

    fn band_width(row: &PlayerScoringPaceRow) -> f64 {
        row.confidence_high.expect("high band") - row.confidence_low.expect("low band")
    }
}
