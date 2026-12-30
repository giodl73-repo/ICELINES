//! Composition of local data providers for the IceLines web router.

use std::sync::Arc;

use icelines_fetch::{
    admin_data::LocalAdminData,
    analytics_cache_store::LocalAnalyticsCache,
    calendar::NhlCalendar,
    career_cohort::LocalCareerCohorts,
    date_range::NhlDateRangeProvider,
    fantasy_reader::SnapshotFantasyReader,
    favorites_evidence::LocalFavoritesEvidence,
    game_boxscore::NhlGameBoxscores,
    game_cache::LocalGameCacheLoader,
    goal_analysis::{default_data_root, LocalGoalAnalysis},
    player_awards::NhlPlayerAwards,
    poach_store::LocalPoachStore,
    query_provider::local_leaderboard_data,
    rinkcraft_reader::SnapshotRinkcraftReader,
    scoring_provider::LocalScoringReader,
    stats_loader::{BundledPlayerDirectory, LocalCareerStats},
    streaks_provider::CachedStreaks,
    transactions::LocalTransactions,
    CardPublicationStore,
};
use icelines_web::WebState;

/// Fill the local adapters while preserving caller-supplied readers and roots.
pub fn configure_local_providers(state: &mut WebState) {
    state.fantasy_reader.get_or_insert_with(|| {
        Arc::new(SnapshotFantasyReader::new(|request| {
            icelines_fetch::fantasy_today_service::assemble_fantasy_today_with(request, || {
                icelines_core::stats_repository::StatsRepository::with_lru_cap(80)
            })
        }))
    });
    state
        .admin_data
        .get_or_insert_with(|| Arc::new(LocalAdminData));
    state
        .game_cache_loader
        .get_or_insert_with(|| Arc::new(LocalGameCacheLoader));
    state
        .player_awards_provider
        .get_or_insert_with(|| Arc::new(NhlPlayerAwards));
    state.rinkcraft_reader.get_or_insert_with(|| {
        Arc::new(SnapshotRinkcraftReader::new(|| {
            icelines_core::stats_repository::StatsRepository::with_lru_cap(80)
        }))
    });
    state
        .poach_store
        .get_or_insert_with(|| Arc::new(LocalPoachStore));
    state
        .scoring_reader
        .get_or_insert_with(|| Arc::new(LocalScoringReader));
    state
        .favorites_evidence_provider
        .get_or_insert_with(|| Arc::new(LocalFavoritesEvidence));
    state
        .analytics_cache_reader
        .get_or_insert_with(|| Arc::new(LocalAnalyticsCache));
    state
        .career_stats_provider
        .get_or_insert_with(|| Arc::new(LocalCareerStats));
    state
        .game_boxscore_provider
        .get_or_insert_with(|| Arc::new(NhlGameBoxscores));
    state
        .streak_provider
        .get_or_insert_with(|| Arc::new(CachedStreaks));
    state
        .player_directory
        .get_or_insert_with(|| Arc::new(BundledPlayerDirectory));
    state
        .transaction_provider
        .get_or_insert_with(|| Arc::new(LocalTransactions::new(state.snapshots_root.as_deref())));
    state
        .date_range_provider
        .get_or_insert_with(|| Arc::new(NhlDateRangeProvider));
    state
        .career_cohort_provider
        .get_or_insert_with(|| Arc::new(LocalCareerCohorts));
    state
        .calendar_provider
        .get_or_insert_with(|| Arc::new(NhlCalendar::default()));
    state
        .leaderboard_data_factory
        .get_or_insert(local_leaderboard_data);
    state.goal_analysis_provider.get_or_insert_with(|| {
        Arc::new(LocalGoalAnalysis::new(
            state
                .goal_analysis_root
                .as_ref()
                .clone()
                .unwrap_or_else(default_data_root),
            state.goal_analysis_live,
        ))
    });
    if let Some(root) = state.card_data_root.as_deref() {
        state
            .matchup_card_reader
            .get_or_insert_with(|| Arc::new(CardPublicationStore::under_data_root(root)));
    }
}
