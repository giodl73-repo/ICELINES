pub use icelines_query_contract::matchup_evidence::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Position, Season, TeamAbbr};
    use crate::season_stats::SeasonType;
    use crate::stats_repository::StatsRepository;
    use crate::view_model::management_behavior::OpponentTacticalStyle;
    use crate::fixtures::stat_catalog_variants::skater_modern;
    use crate::identity::PlayerId;

    fn player(
        player_id: u32,
        hits: u32,
        blocks: u32,
        takeaways: u32,
        giveaways: u32,
    ) -> PlayerRoleSeasonFactsInput {
        PlayerRoleSeasonFactsInput {
            player_id,
            is_defenseman: false,
            games_played: 82,
            even_strength_toi_seconds: 60_000,
            short_handed_toi_seconds: 1_000,
            hits,
            blocked_shots: blocks,
            takeaways,
            giveaways,
            offensive_zone_start_pct: Some(50.0),
        }
    }

    #[test]
    fn player_roles_reward_physical_pressure_and_puck_security() {
        let rows = build_player_matchup_role_evidence(&[
            player(1, 220, 80, 60, 20),
            player(2, 20, 30, 20, 90),
        ])
        .unwrap();
        assert!(rows[0].role.physical_score > rows[1].role.physical_score);
        assert!(rows[0].role.transition_score > rows[1].role.transition_score);
        assert_eq!(rows[0].role.evidence_games, 82);
    }

    #[test]
    fn style_classifier_keeps_low_coverage_as_no_read() {
        let facts = vec![
            TeamStyleSeasonFactsInput {
                team: "NYR".to_owned(),
                season: 20252026,
                games_played: 82,
                event_coverage: 1.0,
                rush_attempts: 500,
                east_west_sequences: 100,
                dump_ins: 100,
                forecheck_recoveries: 40,
                cycle_sequences: 100,
                counterattack_attempts: 100,
            },
            TeamStyleSeasonFactsInput {
                team: "SEA".to_owned(),
                season: 20252026,
                games_played: 8,
                event_coverage: 0.40,
                rush_attempts: 10,
                east_west_sequences: 10,
                dump_ins: 10,
                forecheck_recoveries: 10,
                cycle_sequences: 10,
                counterattack_attempts: 10,
            },
        ];
        let rows = build_opponent_style_evidence(&facts).unwrap();
        assert_eq!(rows[0].style, Some(OpponentTacticalStyle::NorthSouthRush));
        assert_eq!(rows[1].style, None);
        assert!(!rows[1].warnings.is_empty());
    }

    #[test]
    fn tied_archetypes_are_reported_as_balanced() {
        let facts = ["NYR", "SEA"]
            .into_iter()
            .map(|team| TeamStyleSeasonFactsInput {
                team: team.to_owned(),
                season: 20252026,
                games_played: 82,
                event_coverage: 1.0,
                rush_attempts: 100,
                east_west_sequences: 100,
                dump_ins: 100,
                forecheck_recoveries: 100,
                cycle_sequences: 100,
                counterattack_attempts: 100,
            })
            .collect::<Vec<_>>();
        let rows = build_opponent_style_evidence(&facts).unwrap();
        assert!(rows
            .iter()
            .all(|row| row.style == Some(OpponentTacticalStyle::Balanced)));
    }

    fn repository_player(
        player_id: u32,
        position: Position,
        team: &str,
        complete: bool,
    ) -> (
        crate::identity::PlayerIdentity,
        crate::season_stats::SeasonStats,
    ) {
        let (mut identity, mut stats) = skater_modern();
        identity.id = PlayerId(player_id);
        identity.full_name = format!("Player {player_id}");
        identity.name_normalized = format!("player {player_id}");
        stats.player_id = PlayerId(player_id);
        stats.position = position;
        stats.team_stints[0].team = TeamAbbr(team.to_owned());
        if !complete {
            stats.time_on_ice = None;
        }
        (identity, stats)
    }

    #[test]
    fn repository_adapter_rates_current_roster_against_league_peers() {
        let mut repository = StatsRepository::new();
        for (id, position, team, complete) in [
            (1, Position::Center, "NYR", true),
            (2, Position::Defense, "NYR", true),
            (3, Position::LeftWing, "SEA", true),
            (4, Position::Defense, "SEA", true),
            (5, Position::RightWing, "NYR", false),
        ] {
            let (identity, stats) = repository_player(id, position, team, complete);
            repository.upsert_identity(identity).unwrap();
            repository.upsert_stats(stats).unwrap();
        }
        repository.set_current_roster(
            TeamAbbr("NYR".to_owned()),
            Season(20242025),
            SeasonType::Regular,
            [PlayerId(1), PlayerId(2), PlayerId(5)],
        );

        let view = build_team_player_matchup_role_evidence(
            &repository,
            &TeamAbbr("NYR".to_owned()),
            Season(20242025),
            SeasonType::Regular,
        )
        .unwrap();
        assert_eq!(view.roster_skaters, 3);
        assert_eq!(view.rated_skaters, 2);
        assert_eq!(view.league_forward_peers, 2);
        assert_eq!(view.league_defense_peers, 2);
        assert!(view
            .roles
            .iter()
            .all(|row| [1, 2].contains(&row.role.player_id)));
        assert!(view.warnings[0].contains('5'));
    }
}
