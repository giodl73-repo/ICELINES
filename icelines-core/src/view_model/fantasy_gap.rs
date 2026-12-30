pub use icelines_query_contract::fantasy_gap::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures;
    use crate::model::Season;
    use crate::season_stats::SeasonType;

    #[test]
    fn fantasy_roster_gap_ranks_best_available_category_help() {
        let (identity_a, stats_a) = fixtures::stat_catalog_variants::skater_modern();
        let identity_b = fixtures::identity(8479999)
            .name("Block Helper", "block helper")
            .build();
        let stats_b = fixtures::stats(8479999, 20242025, "SEA")
            .realtime(20, 80, 2, 1)
            .build();
        let mut repo = fixtures::test_repo_with(identity_a, stats_a);
        repo.upsert_identity(identity_b).unwrap();
        repo.upsert_stats(stats_b).unwrap();

        let view = FantasyRosterGapView::from_repository(
            &repo,
            FantasyRosterGapInput {
                season: Season(20242025),
                season_type: SeasonType::Regular,
                league: "Main",
                team: "Mine",
                scoring_scheme: "yahoo-standard",
                categories: vec!["blocks".to_string()],
                user_roster_keys: vec!["connor mcdavid".to_string()],
                all_rostered_keys: vec!["connor mcdavid".to_string()],
                limit: 5,
            },
        );

        assert_eq!(view.rows.len(), 1);
        assert_eq!(view.rows[0].category, "blocks");
        assert_eq!(view.rows[0].action, FantasyRosterGapAction::AddNow);
        assert_eq!(view.rows[0].weight, 0.5);
        assert_eq!(
            view.rows[0]
                .best_available
                .as_ref()
                .map(|candidate| candidate.display_name.as_str()),
            Some("Block Helper")
        );
        assert_eq!(
            view.rows[0]
                .best_available
                .as_ref()
                .map(|candidate| candidate.weighted_value),
            Some(40.0)
        );
        assert_eq!(
            view.rows[0]
                .replacement_target
                .as_ref()
                .map(|target| target.display_name.as_str()),
            Some("Connor McDavid")
        );
        assert_eq!(
            view.rows[0]
                .replacement_target
                .as_ref()
                .map(|target| target.delta),
            Some(62.0)
        );
        assert_eq!(
            view.rows[0]
                .replacement_target
                .as_ref()
                .map(|target| target.weighted_delta),
            Some(31.0)
        );
        assert!(view.rows[0].recommendation.contains("Block Helper"));
    }

    #[test]
    fn fantasy_roster_gap_marks_small_positive_delta_as_watch() {
        let (identity_a, stats_a) = fixtures::stat_catalog_variants::skater_modern();
        let identity_b = fixtures::identity(8479998)
            .name("Small Helper", "small helper")
            .build();
        let stats_b = fixtures::stats(8479998, 20242025, "SEA")
            .realtime(20, 19, 2, 1)
            .build();
        let mut repo = fixtures::test_repo_with(identity_a, stats_a);
        repo.upsert_identity(identity_b).unwrap();
        repo.upsert_stats(stats_b).unwrap();

        let view = FantasyRosterGapView::from_repository(
            &repo,
            FantasyRosterGapInput {
                season: Season(20242025),
                season_type: SeasonType::Regular,
                league: "Main",
                team: "Mine",
                scoring_scheme: "yahoo-standard",
                categories: vec!["blocks".to_string()],
                user_roster_keys: vec!["connor mcdavid".to_string()],
                all_rostered_keys: vec!["connor mcdavid".to_string()],
                limit: 5,
            },
        );

        assert_eq!(view.rows[0].action, FantasyRosterGapAction::Watch);
        assert_eq!(
            view.rows[0]
                .replacement_target
                .as_ref()
                .map(|target| target.weighted_delta),
            Some(0.5)
        );
        assert!(view.rows[0].action_reason.contains("small"));
    }

    #[test]
    fn fantasy_roster_gap_marks_non_positive_delta_as_no_action() {
        let (identity_a, stats_a) = fixtures::stat_catalog_variants::skater_modern();
        let identity_b = fixtures::identity(8479997)
            .name("No Upgrade", "no upgrade")
            .build();
        let stats_b = fixtures::stats(8479997, 20242025, "SEA")
            .realtime(20, 18, 2, 1)
            .build();
        let mut repo = fixtures::test_repo_with(identity_a, stats_a);
        repo.upsert_identity(identity_b).unwrap();
        repo.upsert_stats(stats_b).unwrap();

        let view = FantasyRosterGapView::from_repository(
            &repo,
            FantasyRosterGapInput {
                season: Season(20242025),
                season_type: SeasonType::Regular,
                league: "Main",
                team: "Mine",
                scoring_scheme: "yahoo-standard",
                categories: vec!["blocks".to_string()],
                user_roster_keys: vec!["connor mcdavid".to_string()],
                all_rostered_keys: vec!["connor mcdavid".to_string()],
                limit: 5,
            },
        );

        assert_eq!(view.rows[0].action, FantasyRosterGapAction::NoAction);
        assert_eq!(
            view.rows[0]
                .replacement_target
                .as_ref()
                .map(|target| target.weighted_delta),
            Some(0.0)
        );
        assert!(view.rows[0].action_reason.contains("not positive"));
    }
}
