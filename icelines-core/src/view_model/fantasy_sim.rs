pub use icelines_query_contract::fantasy_sim::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Season;
    use crate::season_stats::SeasonType;
    use crate::view_model::{Completeness, SourceKind};
    use crate::{fixtures, Scheme};
    use std::collections::HashMap;

    #[test]
    fn fantasy_simulation_view_ranks_teams_and_classifies_scenarios() {
        let view = FantasySimulationView::from_projection(FantasySimulationInput {
            season: Season(20252026),
            season_type: SeasonType::Regular,
            league: "Main".to_string(),
            scoring_scheme: "yahoo-standard".to_string(),
            horizon: FantasySimulationHorizon::Weeks(4),
            user_team: "Mine".to_string(),
            teams: vec![
                FantasySimulationTeamInput {
                    team: "Mine".to_string(),
                    owner: "me".to_string(),
                    projected_score: 1200.0,
                    games_remaining: 42,
                    rostered_players: 16,
                },
                FantasySimulationTeamInput {
                    team: "Leader".to_string(),
                    owner: "rival".to_string(),
                    projected_score: 1250.0,
                    games_remaining: 44,
                    rostered_players: 16,
                },
            ],
            scenarios: vec![
                FantasySimulationScenarioInput {
                    id: "add-block-helper".to_string(),
                    label: "Add Block Helper".to_string(),
                    add_player: Some("Block Helper".to_string()),
                    drop_player: Some("Bench Forward".to_string()),
                    projected_score_delta: 8.5,
                    projected_games_delta: 1,
                    confidence: FantasySimulationConfidence::Medium,
                },
                FantasySimulationScenarioInput {
                    id: "tiny-stream".to_string(),
                    label: "Tiny Stream".to_string(),
                    add_player: Some("Streamer".to_string()),
                    drop_player: None,
                    projected_score_delta: 1.5,
                    projected_games_delta: 2,
                    confidence: FantasySimulationConfidence::Low,
                },
                FantasySimulationScenarioInput {
                    id: "bad-drop".to_string(),
                    label: "Bad Drop".to_string(),
                    add_player: None,
                    drop_player: Some("Core Player".to_string()),
                    projected_score_delta: -3.0,
                    projected_games_delta: -1,
                    confidence: FantasySimulationConfidence::High,
                },
            ],
            assumptions: vec!["uses current rostered players only".to_string()],
            warnings: vec!["schedule weighting not wired yet".to_string()],
            schedule_available: false,
        });

        assert_eq!(view.rows[0].team, "Leader");
        assert_eq!(view.rows[0].rank, 1);
        assert_eq!(view.rows[1].team, "Mine");
        assert_eq!(view.rows[1].score_gap_to_leader, 50.0);
        assert_eq!(view.scenarios[0].action, FantasySimulationAction::Improve);
        assert_eq!(view.scenarios[1].action, FantasySimulationAction::Watch);
        assert_eq!(view.scenarios[2].action, FantasySimulationAction::Avoid);
        assert_eq!(view.source_state[0].source, SourceKind::FantasyImport);
        assert_eq!(view.source_state[1].source, SourceKind::Schedule);
    }

    #[test]
    fn fantasy_simulation_builder_projects_from_rosters_and_remaining_games() {
        let id = fixtures::identity(8478402)
            .name("Connor McDavid", "connor_mcdavid")
            .build();
        let stats = fixtures::stats(8478402, 20252026, "EDM").build();
        let repo = fixtures::test_repo_with(id, stats);
        let skaters = repo
            .skaters(Season(20252026), SeasonType::Regular)
            .collect::<Vec<_>>();
        let goalies = Vec::new();
        let mut remaining_by_team = HashMap::new();
        remaining_by_team.insert("EDM".to_string(), 10);

        let view = build_fantasy_simulation_view(
            FantasySimulationBuildInput {
                season: Season(20252026),
                season_type: SeasonType::Regular,
                league: "Main".to_string(),
                scoring_scheme: "simple-pts".to_string(),
                horizon: FantasySimulationHorizon::Weeks(4),
                user_team: "Mine".to_string(),
                teams: vec![
                    FantasySimulationRosterTeamInput {
                        team: "Mine".to_string(),
                        owner: "me".to_string(),
                        roster: vec!["connor_mcdavid".to_string()],
                    },
                    FantasySimulationRosterTeamInput {
                        team: "Empty".to_string(),
                        owner: "them".to_string(),
                        roster: Vec::new(),
                    },
                ],
                remaining_by_team,
                scenarios: Vec::new(),
                scenario_rosters: vec![FantasySimulationScenarioRosterInput {
                    id: "add-mcdavid".to_string(),
                    label: "Add McDavid".to_string(),
                    add_player: Some("Connor McDavid".to_string()),
                    drop_player: None,
                    baseline_roster: Vec::new(),
                    scenario_roster: vec!["connor_mcdavid".to_string()],
                    confidence: FantasySimulationConfidence::High,
                }],
                assumptions: Vec::new(),
                warnings: Vec::new(),
                schedule_available: true,
            },
            &skaters,
            &goalies,
            &Scheme::simple_pts(),
        );

        assert_eq!(view.rows[0].team, "Mine");
        assert_eq!(view.rows[0].games_remaining, 10);
        assert!(view.rows[0].projected_score > 80.0);
        assert_eq!(view.rows[1].team, "Empty");
        assert_eq!(view.scenarios[0].action, FantasySimulationAction::Improve);
        assert!(view.scenarios[0].projected_score_delta > 80.0);
        assert_eq!(view.scenarios[0].projected_games_delta, 10);
        assert_eq!(view.source_state[1].state, Completeness::Complete);
    }

    #[test]
    fn fantasy_scenario_roster_resolves_add_and_drop() {
        let id = fixtures::identity(8478402)
            .name("Connor McDavid", "connor_mcdavid")
            .build();
        let stats = fixtures::stats(8478402, 20252026, "EDM").build();
        let repo = fixtures::test_repo_with(id, stats);
        let skaters = repo
            .skaters(Season(20252026), SeasonType::Regular)
            .collect::<Vec<_>>();
        let goalies = Vec::new();
        let baseline = vec!["bench_forward".to_string()];

        let resolution = resolve_fantasy_scenario_roster_details(
            &baseline,
            Some("Connor McDavid"),
            Some("bench"),
            &skaters,
            &goalies,
        )
        .expect("scenario roster resolves");

        assert_eq!(resolution.roster, vec!["connor_mcdavid".to_string()]);
        assert_eq!(
            resolution.resolved_add_player.as_deref(),
            Some("Connor McDavid")
        );
        assert_eq!(
            resolution.resolved_drop_player.as_deref(),
            Some("bench_forward")
        );
    }

    #[test]
    fn fantasy_scenario_roster_errors_when_drop_is_not_on_roster() {
        let id = fixtures::identity(8478402)
            .name("Connor McDavid", "connor_mcdavid")
            .build();
        let stats = fixtures::stats(8478402, 20252026, "EDM").build();
        let repo = fixtures::test_repo_with(id, stats);
        let skaters = repo
            .skaters(Season(20252026), SeasonType::Regular)
            .collect::<Vec<_>>();
        let goalies = Vec::new();
        let baseline = vec!["bench_forward".to_string()];

        let err = resolve_fantasy_scenario_roster_details(
            &baseline,
            Some("Connor McDavid"),
            Some("Ghost Player"),
            &skaters,
            &goalies,
        )
        .expect_err("missing drop player should error");

        assert!(err.contains("was not found on the active fantasy roster"));
    }
}
