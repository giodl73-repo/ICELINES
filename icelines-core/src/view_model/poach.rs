//! Compatibility imports for shared Poach projections.

pub use icelines_query_contract::poach_view::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::PlayerId;
    use crate::model::{Position, Season, TeamAbbr};
    use crate::season_stats::SeasonType;
    use crate::view_model::{
        Completeness, EmptyKind, ReportKind, SemanticToken, SortState, SourceKind, ViewContext,
        ViewWindow,
    };
    use crate::view_model::{MetricUnit, SortDirection, SortKey};

    #[test]
    fn poach_contract_fixture_serializes_context_score_and_explanations() {
        let board = fixture_board();
        let json = serde_json::to_value(&board).expect("serialize poach board");
        let row = &json["rows"][0];

        assert_eq!(json["context"]["window"]["season"], 20252026);
        assert_eq!(json["context"]["window"]["season_type"], "regular");
        assert_eq!(json["query"]["window"], "days14");
        assert_eq!(json["scoring_scheme"], "yahoo-standard");
        assert_eq!(json["scoring_categories"][0], "hits");
        assert_eq!(json["sort"]["key"], "poach_score");
        assert_eq!(json["sort"]["direction"], "desc");

        assert_eq!(row["player_id"], 8482109);
        assert_eq!(row["display_name"], "Hidden Category Fit");
        assert_eq!(row["availability"], "unknown");
        assert_eq!(row["confidence"], "data_limited");
        assert_eq!(row["score"]["final_score"], 62.0);
        assert_eq!(row["components"][0]["kind"], "opportunity_delta");
        assert_eq!(row["components"][0]["status"], "estimated");
        assert_eq!(row["components"][2]["kind"], "category_fit");
        assert_eq!(row["components"][2]["status"], "measured");
        assert_eq!(row["deployment"]["kind"], "unknown");
        assert_eq!(row["explanations"][0]["component"], "category_fit");
        assert_eq!(row["explanations"][0]["impact"], "positive");
        assert_eq!(row["tokens"][0], "category_fit");
    }

    #[test]
    fn poach_fixture_satisfies_contract_invariants() {
        let board = fixture_board();

        assert_eq!(board.contract_errors(), Vec::<String>::new());
        for row in &board.rows {
            assert!(!row.explanations.is_empty());
            assert_eq!(row.score.final_score, row.score.recompute_final());
        }
    }

    #[test]
    fn unknown_deployment_and_availability_are_not_negative_evidence() {
        let row = fixture_unknown_source_row();

        assert!(matches!(row.deployment, DeploymentSignal::Unknown));
        assert_eq!(row.availability, AvailabilityState::Unknown);
        assert_eq!(
            row.component(PoachComponentKind::DeploymentTrend)
                .expect("deployment component")
                .value,
            0.0
        );
        assert_eq!(
            row.component(PoachComponentKind::AvailabilityGap)
                .expect("availability component")
                .value,
            0.0
        );
        assert_eq!(row.contract_errors(), Vec::<String>::new());
    }

    #[test]
    fn poach_report_uses_report_context_and_sections() {
        let board = fixture_board();
        let report = PoachReportView {
            context: poach_report_context(board.context.clone(), "poach-weekly-fixture"),
            scoring_scheme: board.scoring_scheme.clone(),
            scoring_categories: board.scoring_categories.clone(),
            window: board.window,
            source_state: board.source_state.clone(),
            warnings: Vec::new(),
            omissions: vec!["ownership import unavailable".to_string()],
            sections: vec![PoachReportSection {
                id: "top_adds".to_string(),
                title: "Top Adds".to_string(),
                rows: board.rows.clone(),
            }],
        };

        let json = serde_json::to_value(&report).expect("serialize poach report");

        assert_eq!(json["context"]["kind"], "poach");
        assert_eq!(json["context"]["report_id"], "poach-weekly-fixture");
        assert_eq!(json["sections"][0]["id"], "top_adds");
        assert_eq!(json["scoring_categories"][0], "hits");
        assert_eq!(json["sections"][0]["rows"][0]["player_id"], 8482109);
        assert_eq!(json["omissions"][0], "ownership import unavailable");
    }

    #[test]
    fn weekly_report_populates_watched_player_alerts_from_keys() {
        let board = fixture_board();
        let watched = vec!["hidden category fit".to_string()];

        let report =
            weekly_poach_report_from_board_with_watched(board, "Main League", 20, &watched);
        let section = report
            .sections
            .iter()
            .find(|section| section.id == "watched_player_alerts")
            .expect("watched section exists");

        assert_eq!(section.rows.len(), 1);
        assert_eq!(section.rows[0].display_name, "Hidden Category Fit");
    }

    #[test]
    fn watch_rules_builder_merges_persisted_rules_and_source_state() {
        let context = ViewContext::new(ViewWindow::new(Season(20252026), SeasonType::Regular));
        let persisted = WatchRule {
            id: "custom-rule".to_string(),
            label: "Custom rule".to_string(),
            enabled: true,
            trigger: WatchRuleTrigger::CategoryThreshold {
                category: "shots".to_string(),
                threshold: 250.0,
            },
            last_fired: None,
            unsupported_sources: Vec::new(),
        };

        let view = watch_rules_view_with_persisted(context, vec![persisted]);

        assert_eq!(view.context.completeness, Completeness::Partial);
        assert!(view.context.source_state.iter().any(|state| {
            state.source == SourceKind::FantasyImport && state.state == Completeness::Unavailable
        }));
        assert!(view.rules.iter().any(|rule| rule.id == "custom-rule"));
    }

    #[test]
    fn watch_rule_mutation_intent_projects_result_view() {
        let context = poach_context(Season(20252026), SeasonType::Regular);
        let intent = WatchRuleMutationIntent::resolve("player-matthew-knies", false)
            .expect("valid watch rule mutation intent");
        let view = intent.result_view(context, true);

        assert_eq!(view.operation, "disable");
        assert_eq!(view.target, "player-matthew-knies");
        assert_eq!(view.status, crate::MutationStatus::Applied);
        assert!(view.message.contains("player-matthew-knies"));
    }

    #[test]
    fn watch_rule_create_delete_intents_project_result_views() {
        let context = poach_context(Season(20252026), SeasonType::Regular);
        let create =
            WatchRuleMutationIntent::create("player-matthew-knies").expect("valid create intent");
        let view = create.result_view(context.clone(), true);
        assert_eq!(view.operation, "create");
        assert_eq!(view.target, "player-matthew-knies");

        let delete =
            WatchRuleMutationIntent::delete("player-matthew-knies").expect("valid delete intent");
        let view = delete.result_view(context, true);
        assert_eq!(view.operation, "delete");
        assert_eq!(view.target, "player-matthew-knies");
    }

    #[test]
    fn poach_builder_reads_repository_and_preserves_source_gaps() {
        let (identity, stats) = crate::fixtures::stat_catalog_variants::skater_modern();
        let repo = crate::fixtures::test_repo_with(identity, stats);
        let mut query = PoachQuery::new(Season(20242025), SeasonType::Regular, "yahoo-standard");
        query.categories = vec!["hits".to_string(), "blocks".to_string()];
        query.limit = Some(10);

        let board = PoachBoardView::from_repository(&repo, query);

        assert_eq!(board.rows.len(), 1);
        assert_eq!(
            board.scoring_categories,
            vec!["hits".to_string(), "blocks".to_string()]
        );
        assert_eq!(board.context.completeness, Completeness::Partial);
        assert_eq!(board.source_state[0].source, SourceKind::Roster);
        assert_eq!(board.source_state[1].source, SourceKind::Schedule);
        assert_eq!(board.source_state[1].state, Completeness::Unavailable);
        assert_eq!(board.rows[0].display_name, "Connor McDavid");
        assert_eq!(board.rows[0].confidence, PoachConfidence::Medium);
        assert_eq!(
            board.rows[0]
                .component(PoachComponentKind::CategoryFit)
                .expect("category component")
                .status,
            ComponentStatus::Measured
        );
        assert_eq!(board.contract_errors(), Vec::<String>::new());
    }

    #[test]
    fn poach_query_uses_builtin_scheme_categories_when_no_override() {
        let yahoo = PoachQuery::new(Season(20242025), SeasonType::Regular, "yahoo-standard");
        let simple = PoachQuery::new(Season(20242025), SeasonType::Regular, "simple-pts");

        assert!(yahoo.effective_categories().contains(&"hits".to_string()));
        assert!(yahoo.effective_categories().contains(&"blocks".to_string()));
        assert_eq!(simple.effective_categories(), vec!["goals", "assists"]);
    }

    #[test]
    fn poach_builder_marks_imported_rostered_and_available_players() {
        let (identity, stats) = crate::fixtures::stat_catalog_variants::skater_modern();
        let repo = crate::fixtures::test_repo_with(identity, stats);
        let query = PoachQuery::new(Season(20242025), SeasonType::Regular, "yahoo-standard")
            .with_imported_availability(["connor mcdavid"]);

        let board = PoachBoardView::from_repository(&repo, query);

        assert_eq!(board.rows.len(), 1);
        assert_eq!(
            board.rows[0].availability,
            AvailabilityState::ImportedRostered
        );
        assert!(board.source_state.iter().any(|state| {
            state.source == SourceKind::FantasyImport && state.state == Completeness::Complete
        }));
    }

    #[test]
    fn poach_builder_filters_to_imported_available_players() {
        let (identity_a, stats_a) = crate::fixtures::stat_catalog_variants::skater_modern();
        let identity_b = crate::fixtures::identity(8479999)
            .name("Free Agent Fit", "free agent fit")
            .build();
        let stats_b = crate::fixtures::stats(8479999, 20242025, "SEA")
            .realtime(40, 30, 10, 5)
            .build();
        let mut repo = crate::fixtures::test_repo_with(identity_a, stats_a);
        repo.upsert_identity(identity_b).unwrap();
        repo.upsert_stats(stats_b).unwrap();
        let mut query = PoachQuery::new(Season(20242025), SeasonType::Regular, "yahoo-standard")
            .with_imported_availability(["connor mcdavid"]);
        query.availability_filter = PoachAvailabilityFilter::ImportedAvailable;

        let board = PoachBoardView::from_repository(&repo, query);

        assert_eq!(board.rows.len(), 1);
        assert_eq!(board.rows[0].display_name, "Free Agent Fit");
        assert_eq!(
            board.rows[0].availability,
            AvailabilityState::ImportedAvailable
        );
    }

    #[test]
    fn poach_builder_marks_user_roster_separately_from_imported_rostered() {
        let (identity_a, stats_a) = crate::fixtures::stat_catalog_variants::skater_modern();
        let identity_b = crate::fixtures::identity(8479999)
            .name("Leon Draisaitl", "leon draisaitl")
            .build();
        let stats_b = crate::fixtures::stats(8479999, 20242025, "EDM")
            .realtime(25, 20, 210, 40)
            .build();
        let mut repo = crate::fixtures::test_repo_with(identity_a, stats_a);
        repo.upsert_identity(identity_b).unwrap();
        repo.upsert_stats(stats_b).unwrap();
        let query = PoachQuery::new(Season(20242025), SeasonType::Regular, "yahoo-standard")
            .with_imported_league_availability(
                ["connor mcdavid", "leon draisaitl"],
                ["connor mcdavid"],
            );

        let board = PoachBoardView::from_repository(&repo, query);
        let mcdavid = board
            .rows
            .iter()
            .find(|row| row.display_name == "Connor McDavid")
            .expect("mcdavid row");
        let draisaitl = board
            .rows
            .iter()
            .find(|row| row.display_name == "Leon Draisaitl")
            .expect("draisaitl row");

        assert_eq!(mcdavid.availability, AvailabilityState::RosteredByUser);
        assert_eq!(draisaitl.availability, AvailabilityState::ImportedRostered);
    }

    #[test]
    fn poach_builder_not_on_user_roster_keeps_other_rostered_players() {
        let (identity_a, stats_a) = crate::fixtures::stat_catalog_variants::skater_modern();
        let identity_b = crate::fixtures::identity(8479999)
            .name("Leon Draisaitl", "leon draisaitl")
            .build();
        let stats_b = crate::fixtures::stats(8479999, 20242025, "EDM")
            .realtime(25, 20, 210, 40)
            .build();
        let mut repo = crate::fixtures::test_repo_with(identity_a, stats_a);
        repo.upsert_identity(identity_b).unwrap();
        repo.upsert_stats(stats_b).unwrap();
        let mut query = PoachQuery::new(Season(20242025), SeasonType::Regular, "yahoo-standard")
            .with_imported_league_availability(
                ["connor mcdavid", "leon draisaitl"],
                ["connor mcdavid"],
            );
        query.availability_filter = PoachAvailabilityFilter::NotOnUserRoster;

        let board = PoachBoardView::from_repository(&repo, query);
        let names: Vec<_> = board
            .rows
            .iter()
            .map(|row| row.display_name.as_str())
            .collect();

        assert!(!names.contains(&"Connor McDavid"));
        assert!(names.contains(&"Leon Draisaitl"));
    }

    #[test]
    fn watch_alerts_flag_watched_available_and_user_roster_risk() {
        let (identity_a, stats_a) = crate::fixtures::stat_catalog_variants::skater_modern();
        let watched_key = identity_a.full_name.clone();
        let (mut identity_b, stats_b) = crate::fixtures::stat_catalog_variants::low_gp();
        identity_b.full_name = "Risky Roster".to_string();
        identity_b.name_normalized = "risky roster".to_string();
        let risk_key = identity_b.name_normalized.clone();
        let mut repo = crate::fixtures::test_repo_with(identity_a, stats_a);
        repo.upsert_identity(identity_b).unwrap();
        repo.upsert_stats(stats_b).unwrap();

        let query = PoachQuery::new(Season(20242025), SeasonType::Regular, "yahoo-standard")
            .with_imported_league_availability([risk_key.as_str()], [risk_key.as_str()]);
        let board = PoachBoardView::from_repository(&repo, query);
        let alerts = evaluate_watch_alerts(&board, &[watched_key]);
        let triggers: Vec<_> = alerts.alerts.iter().map(|alert| alert.trigger).collect();

        assert!(triggers.contains(&WatchAlertTrigger::WatchedAvailable));
        assert!(triggers.contains(&WatchAlertTrigger::WatchedDeploymentSignal));
        assert!(triggers.contains(&WatchAlertTrigger::UserRosterDropRisk));
    }

    #[test]
    fn poach_builder_missing_window_is_unavailable_empty_state() {
        let repo = crate::stats_repository::StatsRepository::new();
        let query = PoachQuery::new(Season(19981999), SeasonType::Regular, "yahoo-standard");

        let board = PoachBoardView::from_repository(&repo, query);

        assert!(board.rows.is_empty());
        assert_eq!(board.context.completeness, Completeness::Unavailable);
        assert_eq!(
            board.empty_state.as_ref().map(|state| state.kind),
            Some(EmptyKind::MissingSource)
        );
        assert_eq!(board.source_state[0].source, SourceKind::Roster);
    }

    #[test]
    fn poach_builder_team_and_position_filters_lower_into_query() {
        let (identity, stats) = crate::fixtures::stat_catalog_variants::skater_modern();
        let repo = crate::fixtures::test_repo_with(identity, stats);
        let mut query = PoachQuery::new(Season(20242025), SeasonType::Regular, "yahoo-standard");
        query.teams = vec![TeamAbbr("TOR".to_string())];
        query.positions = vec![Position::Center];

        let board = PoachBoardView::from_repository(&repo, query);

        assert!(board.rows.is_empty());
        assert_eq!(
            board.empty_state.as_ref().map(|state| state.kind),
            Some(EmptyKind::NoMatch)
        );
    }

    fn fixture_board() -> PoachBoardView {
        let season = Season(20252026);
        let season_type = SeasonType::Regular;
        let mut query = PoachQuery::new(season, season_type, "yahoo-standard");
        query.categories = vec!["hits".to_string(), "blocks".to_string()];
        query.availability_filter = PoachAvailabilityFilter::Available;
        query.candidate_kind = PoachCandidateKind::CategorySpecialist;
        query.limit = Some(25);
        query.sort = Some("poach_score".to_string());

        let mut board =
            PoachBoardView::new(poach_context(season, season_type), query, "yahoo-standard");
        board.sort = Some(SortState {
            key: SortKey::from("poach_score"),
            label: "Poach Score".to_string(),
            direction: SortDirection::Desc,
        });
        board.source_state = board.context.source_state.clone();
        board.rows = vec![fixture_unknown_source_row()];
        board.confidence_summary.data_limited = 1;
        board
    }

    fn fixture_unknown_source_row() -> PoachPlayerRow {
        PoachPlayerRow {
            player_id: PlayerId(8482109),
            display_name: "Hidden Category Fit".to_string(),
            team: TeamAbbr("SEA".to_string()),
            position: Position::LeftWing,
            availability: AvailabilityState::Unknown,
            recommendation_kinds: vec![RecommendationKind::CategoryFit],
            score: PoachScore {
                final_score: 62.0,
                opportunity_delta: 12.0,
                deployment_trend: 0.0,
                category_fit: 25.0,
                schedule_value: 15.0,
                availability_gap: 0.0,
                roster_need_fit: 10.0,
                risk_discount: 0.0,
            },
            confidence: PoachConfidence::DataLimited,
            components: vec![
                component(
                    PoachComponentKind::OpportunityDelta,
                    "Opportunity",
                    12.0,
                    ScoreRange::new(0.0, 20.0),
                    ComponentStatus::Estimated,
                    Some(SourceKind::Roster),
                    Some(SemanticToken::Rising),
                ),
                component(
                    PoachComponentKind::DeploymentTrend,
                    "Deployment",
                    0.0,
                    ScoreRange::new(0.0, 15.0),
                    ComponentStatus::Unavailable,
                    None,
                    Some(SemanticToken::SourceUnavailable),
                ),
                component(
                    PoachComponentKind::CategoryFit,
                    "Category Fit",
                    25.0,
                    ScoreRange::new(0.0, 25.0),
                    ComponentStatus::Measured,
                    Some(SourceKind::Roster),
                    Some(SemanticToken::CategoryFit),
                ),
                component(
                    PoachComponentKind::ScheduleValue,
                    "Schedule",
                    15.0,
                    ScoreRange::new(0.0, 15.0),
                    ComponentStatus::Measured,
                    Some(SourceKind::Schedule),
                    Some(SemanticToken::ScheduleEdge),
                ),
                component(
                    PoachComponentKind::AvailabilityGap,
                    "Availability",
                    0.0,
                    ScoreRange::new(0.0, 10.0),
                    ComponentStatus::Unavailable,
                    None,
                    Some(SemanticToken::SourceUnavailable),
                ),
                component(
                    PoachComponentKind::RosterNeedFit,
                    "Roster Need",
                    10.0,
                    ScoreRange::new(0.0, 15.0),
                    ComponentStatus::Estimated,
                    Some(SourceKind::FantasyImport),
                    Some(SemanticToken::SupportingEvidence),
                ),
                component(
                    PoachComponentKind::RiskDiscount,
                    "Risk",
                    0.0,
                    ScoreRange::new(0.0, 30.0),
                    ComponentStatus::Estimated,
                    Some(SourceKind::Transactions),
                    Some(SemanticToken::Risk),
                ),
            ],
            deployment: DeploymentSignal::Unknown,
            schedule_summary: "4 games in next 14 days".to_string(),
            category_fit_summary: "Hits and blocks fit active scheme".to_string(),
            risk_summary: None,
            explanations: vec![
                PoachExplanation {
                    component: PoachComponentKind::CategoryFit,
                    status: ComponentStatus::Measured,
                    impact: ExplanationImpact::Positive,
                    token: SemanticToken::CategoryFit,
                    message: "Strong hits/blocks value under yahoo-standard".to_string(),
                    source: Some(SourceKind::Roster),
                    freshness: None,
                },
                PoachExplanation {
                    component: PoachComponentKind::DeploymentTrend,
                    status: ComponentStatus::Unavailable,
                    impact: ExplanationImpact::Omission,
                    token: SemanticToken::SourceUnavailable,
                    message: "Line and PP data unavailable; no deployment penalty applied"
                        .to_string(),
                    source: None,
                    freshness: None,
                },
            ],
            tokens: vec![SemanticToken::CategoryFit, SemanticToken::ScheduleEdge],
        }
    }

    fn component(
        kind: PoachComponentKind,
        label: &str,
        value: f64,
        range: ScoreRange,
        status: ComponentStatus,
        source: Option<SourceKind>,
        token: Option<SemanticToken>,
    ) -> PoachScoreComponent {
        PoachScoreComponent {
            kind,
            label: label.to_string(),
            value,
            range,
            status,
            unit: MetricUnit::Score,
            source,
            token,
        }
    }
}
