#![deny(unsafe_code)]

pub mod admin_data;
pub mod aggregate;
pub mod ahl;
pub mod ahl_cross_league_value;
pub mod ahl_organization_status;
pub mod ahl_player_value;
pub mod ahl_preseason_facts;
pub mod ahl_professional_games;
pub mod ahl_prospect_status;
pub mod ahl_recall_readiness;
pub mod ahl_rollover;
pub mod ahl_transaction_state;
pub mod ahl_transactions;
pub mod ahl_waiver_clearance;
pub mod analytics_cache_store;
pub mod atomic_write;
pub mod boxscore_client;
pub mod boxscore_to_night_line;
pub mod bundled;
pub mod calendar;
pub mod cache;
pub mod capwages;
pub mod card_publication_store;
pub mod career;
pub mod career_cohort;
pub mod career_landing;
pub mod chunkstore;
pub mod contracts_csv;
pub mod csv_loader;
pub mod datastore;
pub mod draft_pick_history;
pub mod error;
pub mod fantasy_daily;
pub mod fantasy_db;
pub mod poach_store;
pub mod fantasy_decision_review_service;
pub mod fantasy_import;
pub mod fantasy_matchup;
pub mod fantasy_readiness_service;
pub mod fantasy_reader;
pub mod fantasy_today_service;
pub mod fantasy_week_plan_service;
pub mod favorites_evidence;
pub mod fetch_lock;
pub mod fletch;
pub mod game_boxscore;
pub mod game_cache;
pub mod game_prediction_edge_assembler;
pub mod game_prediction_edge_package;
pub mod game_prediction_outcomes;
pub mod goal_analysis;
pub mod goal_control_candidates;
pub mod goal_event_windows;
pub mod goal_geometry;
pub mod goal_marker_motion;
pub mod goal_puck_distance_history;
pub mod goal_sample_proximity;
pub mod goal_sample_scene;
pub mod goal_sequence_audit;
pub mod goal_sequence_summary;
pub mod goal_visualizer;
pub mod goalie_geometry;
pub mod historical_goalie_prediction_edge;
pub mod historical_official_prediction_edge;
pub mod historical_prediction_edge;
pub mod identity_review_workboard;
pub mod line_chemistry_outcome;
pub mod management_behavior_source;
pub mod manifest;
pub mod moneypuck;
pub mod moneypuck_goalie_game;
pub mod moneypuck_line_acquisition;
pub mod moneypuck_line_baseline;
pub mod moneypuck_line_chemistry;
pub mod moneypuck_team_game;
pub mod nhl_api;
pub mod player_awards;
pub mod nhl_goalie_translation;
pub mod official_identity_acquisition;
pub mod opposition_geometry;
pub mod organization_window_completion;
pub mod organization_window_history;
pub mod player_line_matchup_profile;
pub mod playoffs_bundle;
pub mod prospect_career;
pub mod prospect_census;
pub mod prospect_discovery;
pub mod prospect_population;
pub mod prospect_source_audit;
pub mod query_provider;
pub mod records_provider;
pub mod resolver;
pub mod rinkcraft_character;
pub mod rinkcraft_history;
pub mod rinkcraft_numbers;
pub mod rinkcraft_profile;
pub mod rinkcraft_reader;
pub mod rinkcraft_style;
pub mod scenario_registry;
pub mod schedule_remaining;
pub mod schema;
pub mod scoring_outlook_provider;
pub mod scoring_provider;
pub mod series_momentum_builder;
pub mod shift_chart;
pub mod shift_profile;
pub mod snapshot;
pub mod source_acquisition;
pub mod source_catalog;
pub mod source_package_builder;
pub mod source_package_store;
pub mod stats_loader;
pub mod streaks_provider;
pub mod sync_engine;
pub mod teams;
pub mod transactions;

// Hart.5c.7: PlayerRepository / GoalieRepository / Player / Goalie / player_builder
// all deleted. Every consumer reads StatsRepository + PlayerView<'_> via
// `stats_loader::load_into_repo`.

pub use analytics_cache_store::{
    AnalyticsCacheRead, AnalyticsCacheStore, AnalyticsCacheStoreError,
};
pub use boxscore_client::{aggregate_profiles, aggregate_shift_profiles, BoxscoreClient};
pub use bundled::{
    get_bios as get_bundled_bios, get_playoffs as get_bundled_playoffs,
    get_stats as get_bundled_stats, load_bios_with_fallback, load_playoffs,
    load_stats_with_fallback, BUNDLED_SEASONS,
};
pub use cache::Cache;
pub use card_publication_store::{
    CardPublicationCatalog, CardPublicationEntry, CardPublicationKey, CardPublicationStore,
    CardPublicationStoreError, CARD_PUBLICATION_CATALOG_JSON_SCHEMA,
    CARD_PUBLICATION_CATALOG_SCHEMA,
};
pub use career::load_career;
#[cfg(feature = "canonical-source-compat")]
pub use draft_pick_history::acquire_draft_pick_value_curve;
pub use draft_pick_history::{
    build_draft_pick_outcome_set, DraftPickCurveAcquisitionView,
    DraftPickOutcomeBuildConfig, DraftPickOutcomeBuildError, DraftPickOutcomeSet,
    DraftPickSeasonAppearance, HistoricalDraftClass, HistoricalDraftSelection,
    DRAFT_PICK_CURVE_ACQUISITION_SCHEMA, DRAFT_PICK_OUTCOME_SET_SCHEMA,
};
pub use error::FetchError;
pub use game_prediction_edge_assembler::{
    assemble_game_prediction_evidence, attach_player_line_matchup_forecast,
    fingerprint_special_teams_scores, rank_special_teams_forms,
    GamePredictionEvidenceAssemblerError, GamePredictionEvidenceAssembly,
    GamePredictionGameAssemblyInput, GamePredictionGoalieCandidate,
    GamePredictionSpecialTeamsScore, GamePredictionTeamAssemblyInput,
};
pub use game_prediction_edge_package::{
    build_game_prediction_edge_evidence_package,
    build_preseason_game_prediction_edge_evidence_package,
    load_game_prediction_edge_evidence_package, store_game_prediction_edge_evidence_package,
    GamePredictionEdgeEvidencePackage, GamePredictionEdgePackageError,
    GamePredictionEvidencePackageBuildInput, GamePredictionEvidencePackageBuildResult,
    GamePredictionEvidenceSource, GamePredictionEvidenceSourceAuthority,
    GAME_PREDICTION_EDGE_PACKAGE_JSON_SCHEMA, GAME_PREDICTION_EDGE_PACKAGE_SCHEMA,
};
pub use game_prediction_outcomes::{
    build_official_game_outcome_set, OfficialGameOutcomeError, OfficialGameOutcomeSet,
    OFFICIAL_GAME_OUTCOME_SET_JSON_SCHEMA, OFFICIAL_GAME_OUTCOME_SET_SCHEMA,
};
pub use historical_goalie_prediction_edge::{
    build_historical_goalie_edge_package, HistoricalGoalieEdgeBuildResult,
    HistoricalGoalieEdgeError, HistoricalMoneyPuckGoalieInput,
};
pub use historical_official_prediction_edge::{
    build_historical_confirmed_edge_package, HistoricalConfirmedEdgeBuildResult,
    HistoricalOfficialBoxscoreInput, HistoricalOfficialEdgeError,
};
pub use historical_prediction_edge::{
    build_historical_moneypuck_edge_package, HistoricalMoneyPuckTeamInput,
    HistoricalPredictionEdgeBuildResult, HistoricalPredictionEdgeError,
};
pub use icelines_source_contract::draft_pick_ownership_csv::{
    parse_draft_pick_ownership_csv, DraftPickOwnershipCsvError,
};
pub use icelines_source_contract::moneypuck_line_game::{
    moneypuck_line_game_url, moneypuck_line_summary_url, parse_moneypuck_line_games,
    parse_moneypuck_line_summary, MoneyPuckLineGameError, MoneyPuckLineGameRow,
    MoneyPuckLineSummaryRow,
};
pub use icelines_source_contract::moneypuck_skater_game::{
    moneypuck_skater_career_game_url, parse_moneypuck_skater_games, MoneyPuckSkaterGameError,
    MoneyPuckSkaterGameRow,
};
pub use icelines_source_contract::prospect_population::ProspectPopulationSourceFamily;
pub use identity_review_workboard::build_identity_review_workboard_from_source_package;
pub use line_chemistry_outcome::{
    build_shift_adjusted_chemistry_evidence, ShiftAdjustedChemistryAdapterView,
    ShiftAdjustedUnitOutcomeInput, SHIFT_ADJUSTED_CHEMISTRY_ADAPTER_SCHEMA,
    SHIFT_ADJUSTED_UNIT_OUTCOME_SCHEMA,
};
pub use management_behavior_source::{
    fetch_team_behavior_league_evidence, BehaviorEvidenceSourceView,
    TeamBehaviorLeagueEvidenceView, TeamBehaviorSeasonEvidenceView,
    TEAM_BEHAVIOR_LEAGUE_EVIDENCE_SCHEMA,
};
pub use moneypuck::{parse_csv as parse_moneypuck_csv, MoneyPuckStats};
pub use moneypuck_goalie_game::{
    derive_trailing_goalie_form, moneypuck_goalie_game_url, parse_moneypuck_goalie_games,
    MoneyPuckGoalieGameError, MoneyPuckGoalieGameRow, MoneyPuckTrailingGoalieForm,
};
pub use moneypuck_line_acquisition::{
    build_moneypuck_line_chemistry_from_package, MoneyPuckLineChemistryAcquisitionView,
    MoneyPuckLineChemistrySourcePackage, MONEYPUCK_LINE_CHEMISTRY_ACQUISITION_SCHEMA,
    MONEYPUCK_LINE_CHEMISTRY_SOURCE_PACKAGE_SCHEMA,
};
pub use moneypuck_line_baseline::{
    build_moneypuck_unit_baselines, MoneyPuckUnitBaselineConfig, MoneyPuckUnitBaselineExclusion,
    MoneyPuckUnitBaselineExclusionReason, MoneyPuckUnitBaselineSetView,
    MONEYPUCK_UNIT_BASELINE_SET_SCHEMA,
};
pub use moneypuck_line_chemistry::{
    build_moneypuck_line_chemistry, MoneyPuckLineChemistryView, PregameUnitXgBaseline,
    UnitBaselineComponent, MONEYPUCK_LINE_CHEMISTRY_SCHEMA, PREGAME_UNIT_XG_BASELINE_SCHEMA,
};
pub use moneypuck_team_game::{
    derive_opponent_adjusted_xg_form, derive_trailing_special_teams_form, derive_trailing_xg_form,
    moneypuck_team_game_url, parse_moneypuck_team_games, MoneyPuckOpponentAdjustedXgForm,
    MoneyPuckTeamGameError, MoneyPuckTeamGameRow, MoneyPuckTrailingSpecialTeamsForm,
    MoneyPuckTrailingXgForm,
};
pub use nhl_api::NhlApiClient;
pub use nhl_goalie_translation::{
    build_nhl_goalie_translation_ledger, complete_lineup_goalies_with_training_camp,
    validate_nhl_goalie_translation_ledger, NhlGoalieTranslationLedgerRow,
    NhlGoalieTranslationLedgerView, NhlGoalieTranslationUnavailableRow,
    NHL_GOALIE_TRANSLATION_LEDGER_SCHEMA,
};
#[cfg(feature = "canonical-source-compat")]
pub use official_identity_acquisition::acquire_official_identity_candidates;
pub use official_identity_acquisition::{
    build_official_identity_review_ledger,
    fetch_official_player_landing_cachelines, fetch_official_player_search_cachelines,
    official_player_search_request, OfficialIdentityAcquisitionOptions,
};
pub use organization_window_completion::{
    build_organization_window_completion_status, OrganizationWindowCompletionError,
    OrganizationWindowCompletionState, OrganizationWindowCompletionStatusView,
    OrganizationWindowHoldoutGateState, OrganizationWindowHoldoutGateView,
    OrganizationWindowIncompleteProfileView, OrganizationWindowSourceGateView,
    ORGANIZATION_WINDOW_COMPLETION_STATUS_JSON_SCHEMA,
    ORGANIZATION_WINDOW_COMPLETION_STATUS_SCHEMA,
};
pub use organization_window_history::{
    build_historical_organization_window_origin,
    build_organization_window_future_holdout_registration,
    build_organization_window_standings_snapshot, historical_franchise_organization,
    historical_organization_window_manifest, score_organization_window_future_holdout,
    OrganizationWindowFutureHoldoutRegistration, OrganizationWindowFutureHoldoutResult,
    OrganizationWindowHistoricalOriginArtifact, OrganizationWindowHistoryError,
    OrganizationWindowHoldoutAcceptanceRule, OrganizationWindowStandingRow,
    OrganizationWindowStandingsSnapshot, NHL_STANDINGS_SOURCE_BASE,
    ORGANIZATION_WINDOW_FUTURE_HOLDOUT_REGISTRATION_JSON_SCHEMA,
    ORGANIZATION_WINDOW_FUTURE_HOLDOUT_REGISTRATION_SCHEMA,
    ORGANIZATION_WINDOW_FUTURE_HOLDOUT_RESULT_JSON_SCHEMA,
    ORGANIZATION_WINDOW_FUTURE_HOLDOUT_RESULT_SCHEMA,
    ORGANIZATION_WINDOW_HISTORICAL_IDENTITY_VERSION, ORGANIZATION_WINDOW_HISTORICAL_MANIFEST_ID,
    ORGANIZATION_WINDOW_HISTORICAL_ORIGIN_JSON_SCHEMA,
    ORGANIZATION_WINDOW_HISTORICAL_ORIGIN_SCHEMA, ORGANIZATION_WINDOW_STANDINGS_JSON_SCHEMA,
    ORGANIZATION_WINDOW_STANDINGS_SCHEMA,
};
pub use player_line_matchup_profile::{
    build_player_line_matchup_profiles, PlayerLineMatchupProfileAdapterView,
    PLAYER_LINE_MATCHUP_PROFILE_ADAPTER_SCHEMA,
};
pub use playoffs_bundle::PlayoffsBundle;
pub use prospect_career::{
    build_prospect_career_context_draft, build_prospect_career_discovery,
    build_prospect_program_from_camp_and_career_store, ProspectCareerContextDraftConfig,
    ProspectCareerContextIdentityInput, ProspectCareerDiscoveryView, ProspectCareerExclusionReason,
    ProspectCareerExclusionView, ProspectCareerProgramComposition, ProspectCareerProgramConfig,
    PROSPECT_CAREER_DISCOVERY_SCHEMA,
};
#[cfg(feature = "canonical-source-compat")]
pub use prospect_census::{
    build_prospect_census_from_source_package, select_controlled_prospect_studies,
};
pub use prospect_census::{
    build_prospect_census_pipeline_from_discoveries, ControlledProspectStudySelection,
    ProspectCensusPipelineEvidence, ProspectCensusPlayerPipelineEvidence,
    ProspectStudyControlExclusion, ProspectStudyControlExclusionReason,
    PROSPECT_CENSUS_COMPOSER_VERSION, PROSPECT_CENSUS_PIPELINE_SCHEMA,
};
pub use prospect_discovery::{
    build_prospect_league_context_draft, build_prospect_league_discovery, ProspectLeagueContext,
    ProspectLeagueContextAuthority, ProspectLeagueContextDraftConfig,
    ProspectLeagueContextExclusionReason, ProspectLeagueContextExclusionView,
    ProspectLeagueDiscoveryView, ProspectLeagueExclusionReason, ProspectLeagueExclusionView,
    ProspectLeaguePlayerContext, PROSPECT_LEAGUE_CONTEXT_SCHEMA, PROSPECT_LEAGUE_DISCOVERY_SCHEMA,
};
pub use prospect_population::{
    ProspectPopulationAuditView, ProspectPopulationCandidate, ProspectPopulationOverlay,
    ProspectPopulationRelationship, ProspectPopulationTeamAuditView,
    PROSPECT_POPULATION_AUDIT_SCHEMA, PROSPECT_POPULATION_OVERLAY_SCHEMA,
};
#[cfg(feature = "canonical-source-compat")]
pub use prospect_source_audit::{run_prospect_source_audit, run_prospect_source_audit_with_artifacts};
pub use prospect_source_audit::{
    ProspectSourceAuditArtifacts, ProspectSourceAuditError, ProspectSourceAuditInput,
};
pub use resolver::PlayerResolver;
pub use scenario_registry::{
    ResolvedTeamSeasonScenario, ScenarioImportDisposition, ScenarioImportResult,
    ScenarioRegistryStore, ScenarioRegistryStoreError,
};
pub use shift_chart::{
    build_shift_overlap_report, OfficialShiftChartResponse, OfficialShiftChartRow,
    ShiftOverlapPairRow, ShiftOverlapPlayerRow, ShiftOverlapReport, ShiftOverlapTrioRow,
    SHIFT_CHART_SOURCE, SHIFT_OVERLAP_SCHEMA,
};
pub use shift_profile::{LinematePair, ShiftProfile};
pub use source_acquisition::{
    acquire_source_objects, AcquiredSourceObject, SourceAcquisitionError, SourceAcquisitionReport,
    SourceAcquisitionRequest,
};
pub use source_catalog::{
    ProspectSourceCatalog, ProspectSourceCatalogError, ProspectSourceCatalogTarget,
    ProspectSourceCatalogTemplate, PROSPECT_SOURCE_CATALOG_SCHEMA,
};
pub use source_package_builder::{build_source_package, SourcePackageBuildInput};
pub use source_package_store::{SourcePackageStore, SourcePackageStoreError};
pub use teams::{nhl_teams_for_season, ALL_NHL_TEAMS};
pub mod date_range;
pub mod rinkcraft_stat_refresh;
