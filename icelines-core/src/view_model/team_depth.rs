pub use icelines_query_contract::team_depth::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::model::{Position, Season, TeamAbbr};
    use crate::season_stats::SeasonType;
    use crate::cross_team::ScoringMode;
    use crate::identity::PlayerId;
    use crate::stats_repository::{PlayerView, StatsRepository};

    fn repo_with_depth_players() -> StatsRepository {
        let mut repo = StatsRepository::new();
        for (id, name, position, hand, team) in [
            (1, "Left Wing One", Position::LeftWing, "L", "SEA"),
            (2, "Center One", Position::Center, "L", "SEA"),
            (3, "Right Wing One", Position::RightWing, "R", "SEA"),
            (4, "Left Defense", Position::Defense, "L", "SEA"),
            (5, "Right Defense", Position::Defense, "R", "SEA"),
            (6, "Other Team Center", Position::Center, "L", "EDM"),
        ] {
            repo.upsert_identity(
                fixtures::identity(id)
                    .name(name, &name.to_ascii_lowercase())
                    .shoots(hand)
                    .build(),
            )
            .unwrap();
            repo.upsert_stats(
                fixtures::stats(id, 20252026, team)
                    .position(position)
                    .build(),
            )
            .unwrap();
        }
        repo
    }

    #[test]
    fn l0_team_depth_chart_view_projects_tui_columns() {
        let repo = repo_with_depth_players();
        let skaters: Vec<PlayerView<'_>> = repo
            .skaters(Season(20252026), SeasonType::Regular)
            .collect();
        let view = TeamDepthChartView::from_player_views(
            TeamAbbr("SEA".to_string()),
            Season(20252026),
            SeasonType::Regular,
            true,
            &skaters,
            &[],
            ScoringMode::Pace,
        );

        assert_eq!(view.scoring_mode, "Pts/82");
        assert_eq!(
            view.columns
                .iter()
                .map(|column| column.key.as_str())
                .collect::<Vec<_>>(),
            vec!["lw", "c", "rw", "ld", "rd"]
        );
        assert_eq!(view.columns[0].players[0].display_name, "Left Wing One");
        assert_eq!(view.columns[1].players[0].display_name, "Center One");
        assert_eq!(view.columns[2].players[0].display_name, "Right Wing One");
        assert_eq!(view.columns[3].players[0].display_name, "Left Defense");
        assert_eq!(view.columns[4].players[0].display_name, "Right Defense");
        assert_eq!(view.columns[0].players[0].score, 93.7);
    }

    #[test]
    fn l0_team_trade_impact_view_projects_before_after_depth() {
        let repo = repo_with_depth_players();
        let season = Season(20252026);
        let season_type = SeasonType::Regular;
        let roster = repo.team_roster(&TeamAbbr("SEA".to_string()), season, season_type);
        let player_out = repo.view(PlayerId(3), season, season_type).unwrap();
        let player_in = repo.view(PlayerId(6), season, season_type).unwrap();

        let view = TeamTradeImpactView::from_player_views(
            TeamAbbr("SEA".to_string()),
            season,
            season_type,
            &roster,
            player_in,
            player_out,
        );

        assert_eq!(view.team.as_str(), "SEA");
        assert_eq!(view.player_out.display_name, "Right Wing One");
        assert_eq!(view.player_in.display_name, "Other Team Center");
        assert!(view.forward_lines.iter().any(|line| line
            .before
            .iter()
            .flatten()
            .any(|slot| slot.display_name == "Right Wing One")));
        assert!(!view.forward_lines.iter().any(|line| line
            .after
            .iter()
            .flatten()
            .any(|slot| slot.display_name == "Right Wing One")));
        let placed_in = view
            .forward_lines
            .iter()
            .flat_map(|line| line.after.iter().flatten())
            .find(|slot| slot.display_name == "Other Team Center")
            .expect("incoming player should be placed after swap");
        assert_eq!(placed_in.team.as_str(), "SEA");
    }
}
