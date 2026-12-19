//! `WebState` — shared application state passed to every handler.
//!
//! Per the spec's "Concurrency & state" section
//! (`design/specs/web-dashboard.md`), the web server does NOT share
//! `App` with a running TUI process. They are different processes; the
//! only shared state is `~/.icelines/config.toml` and
//! `~/.icelines/icelines.db`.
//!
//! ## King.1.1 shape — empty
//!
//! Today this struct holds no fields — King.1's stub `/` handler doesn't
//! need state. The struct exists so handler signatures and the router
//! API are stable; later sub-phases add fields without changing the
//! `Router::with_state` plumbing.
//!
//! ## Target shape (post-King.1.2 .. King.9)
//!
//! ```ignore
//! pub struct WebState {
//!     pub repo: Arc<RwLock<StatsRepository>>,
//!     pub config: Arc<RwLock<Config>>,
//!     pub fantasy_db: Arc<FantasyDb>,
//!     pub group_db: Arc<GroupDb>,
//!     pub cache: Arc<ResponseCache>,
//! }
//! ```
//!
//! Whether the repository is `Arc<RwLock<StatsRepository>>` or sits
//! behind a `LocalSet`/actor pattern is the King.1.2 decision; the
//! choice gets recorded in the King.1 plan file's "Outcomes" block.
//! `Config` lives in `icelines-cli` today and may move to
//! `icelines-core` if King.6 needs it shared without inverting the
//! crate dependency chain.

use std::path::PathBuf;
use std::sync::Arc;

use icelines_core::stats_repository::StatsRepository;
use icelines_domain_kit::identity::PlayerId;
use icelines_query_contract::player_card::PlayerCardView;
use icelines_query_contract::season::Season;
use icelines_query_contract::season_stats::SeasonType;
use icelines_query_contract::signals::PlayerSignalsView;
use icelines_query_contract::roster_stats::RepoError;
use icelines_query_contract::admin_data::AdminData;
use icelines_query_contract::analytics_cache::AnalyticsCacheReader;
use icelines_query_contract::card_document::CardDocumentView;
use icelines_query_contract::card_publication::MatchupCardReader;
use icelines_query_contract::fantasy::FantasyReader;
use icelines_query_contract::favorites_evidence::{FavoritesEvidence, SkaterNightLine};
use icelines_query_contract::game_cache::GameCacheLoader;
use icelines_query_contract::career_history::{
    extract_pre_nhl_stints, CareerCohortProvider, CareerStatsProvider, CareerStint,
};
use icelines_query_contract::poach::PoachStore;
use icelines_query_contract::player_awards::PlayerAwardsProvider;
use icelines_query_contract::player_directory::PlayerDirectory;
use icelines_query_contract::query_provider::{DataProvider, DataProviderFactory};
use icelines_query_contract::rinkcraft::{RinkcraftProfileSeed, RinkcraftReader};
use icelines_query_contract::scoring::ScoringReader;
use icelines_query_contract::streaks::StreakProvider;
use icelines_source_contract::calendar::CalendarProvider;
use icelines_source_contract::game_boxscore::GameBoxscoreProvider;
use icelines_source_contract::goal_analysis::GoalAnalysisProvider;
use icelines_source_contract::transactions::{Transaction, TransactionProvider};
use tokio::sync::RwLock;

use crate::config::WebConfig;

pub type WebFantasyReader = dyn FantasyReader<
    Daily = icelines_query_contract::fantasy_daily::FantasyDailyDeltaView,
    Matchup = icelines_query_contract::fantasy_matchup::FantasyMatchupWeekView,
    RosterShape = icelines_query_contract::roster_shape::RosterShapeValidationView,
    Today = icelines_query_contract::fantasy_today::FantasyTodayV2View,
    Readiness = icelines_query_contract::fantasy_readiness::FantasyReadinessView,
    Workflow = icelines_query_contract::fantasy_readiness::FantasyReadinessWorkflow,
    DecisionReview = icelines_query_contract::fantasy_decision_review::FantasyDecisionReviewView,
>;

pub type WebAdminData = dyn AdminData;

pub type WebRinkcraftReader = dyn RinkcraftReader<
    Repository = RinkcraftProfileSeed,
    Request = icelines_query_contract::rinkcraft_profile::RinkcraftProfileRequest,
    Profile = icelines_query_contract::rinkcraft_profile::RinkcraftStatProfile,
    Characters = icelines_query_contract::rinkcraft_character::CharacterCatalog,
    History = icelines_query_contract::rinkcraft_history::NumericalHistory,
>;

pub type WebScoringReader = dyn ScoringReader<
    Game = icelines_query_contract::scoring_projection::GameScoringReportView,
    Team = icelines_query_contract::scoring_projection::TeamScoringProfileView,
    Player = icelines_query_contract::scoring_projection::PlayerScoringProfileView,
    TeamOutlook = icelines_query_contract::scoring_outlook::TeamScoringOutlookView,
    ScheduleStatus = icelines_query_contract::scoring_outlook::TeamScoringOutlookSourceStatus,
    Tonight = icelines_query_contract::scoring_projection::TonightScoringIntelView,
>;

/// Shared state handed to every handler via axum's
/// `State<WebState>` extractor.
///
/// Cloning a `WebState` clones the inner `Arc`s — cheap, no deep copy.
/// Per the spec's "Lock discipline" subsection, reads take
/// `repo.read().await` (concurrent, non-blocking) and writes take
/// `repo.write().await` (exclusive, brief). Lazy career fan-outs build
/// a temp repo, then take the write lock only for the LRU swap — so the
/// 50ms fan-out NEVER blocks readers.
#[derive(Clone, Default)]
pub struct WebState {
    /// Live game detail inputs.
    pub game_boxscore_provider: Option<Arc<dyn GameBoxscoreProvider>>,
    /// Boxscore and play-by-play reads for streak views.
    pub streak_provider: Option<Arc<dyn StreakProvider>>,
    /// Player awards from official NHL landing evidence.
    pub player_awards_provider: Option<Arc<dyn PlayerAwardsProvider>>,
    /// Player identities supplied by the server.
    pub player_directory: Option<Arc<dyn PlayerDirectory>>,
    /// Local fantasy projections.
    pub fantasy_reader: Option<Arc<WebFantasyReader>>,
    /// Data and snapshot administrative storage.
    pub admin_data: Option<Arc<WebAdminData>>,
    /// Explicit game-cache load operations.
    pub game_cache_loader: Option<Arc<dyn GameCacheLoader>>,
    /// Cached game lines and career enrichment for favorites.
    pub favorites_evidence_provider: Option<Arc<dyn FavoritesEvidence<SkaterNightLine>>>,
    /// Poach watch rules and imported roster availability.
    pub poach_store: Option<Arc<dyn PoachStore>>,
    /// Rinkcraft snapshots and evidence profiles.
    pub rinkcraft_reader: Option<Arc<WebRinkcraftReader>>,
    /// Read-only scoring and schedule projections.
    pub scoring_reader: Option<Arc<WebScoringReader>>,
    /// Cached match evidence supplied by the server for records routes.
    pub records_provider: Option<Arc<dyn icelines_query_contract::records::RecordsProvider>>,
    /// Prepared analytics records supplied by the server.
    pub analytics_cache_reader: Option<Arc<dyn AnalyticsCacheReader>>,
    /// Transaction rows supplied by the server.
    pub transaction_provider: Option<Arc<dyn TransactionProvider>>,
    /// Local history inputs for the career leaderboard.
    pub career_cohort_provider: Option<Arc<dyn CareerCohortProvider>>,
    /// Normalized NHL career records supplied by the server.
    pub career_stats_provider: Option<Arc<dyn CareerStatsProvider<RepoError>>>,
    /// Historical date-window and roster capture operations.
    pub date_range_provider: Option<Arc<dyn icelines_source_contract::date_range::DateRangeProvider>>,
    /// Calendar data adapter supplied by the server.
    pub calendar_provider: Option<Arc<dyn CalendarProvider>>,
    /// Optional full query parser supplied by the server composition root.
    pub leaderboard_query: Option<icelines_query_contract::leaderboard::PrepareLeaderboardFilters>,
    /// Request-scoped data access for advanced leaderboard filters.
    pub leaderboard_data_factory: Option<DataProviderFactory>,
    /// Goal evidence cache and live-source policy supplied by the boot layer.
    pub goal_analysis_root: Arc<Option<PathBuf>>,
    pub goal_analysis_live: bool,
    pub goal_analysis_provider: Option<Arc<dyn GoalAnalysisProvider>>,
    /// `StatsRepository` behind a tokio RwLock so multi-threaded axum
    /// handlers can read concurrently. Phase Hart's `!Send + !Sync`
    /// soft-lint is bypassed via `icelines-core`'s `send-sync` feature
    /// (King.1.2 decision). The borrow checker still prevents
    /// concurrent mutation through `&` shared access.
    pub repo: Arc<RwLock<StatsRepository>>,

    /// Active-season slice for the sticky header rendered on every
    /// page. King.1.x patch (broadcast finding): advanced from the
    /// originally-planned King.6 to King.1.4 so the askama base
    /// template can render the active label without re-architecture.
    /// King.6's PATCH `/api/v1/active-season` mutates this through
    /// `RwLock::write`.
    pub config: Arc<RwLock<WebConfig>>,

    /// `~/.icelines/snapshots/` — passed to handlers that need to
    /// reconstruct a `SnapshotStore` for non-stats payloads
    /// (such as cached games). Wrapped in `Arc<PathBuf>` so the per-
    /// request clone is one pointer bump. `None` in unit-test
    /// constructors that don't touch disk.
    pub snapshots_root: Arc<Option<PathBuf>>,
    /// Local sealed-card publication data root. Matchup handlers resolve the
    /// fingerprinted catalog here without rebuilding card values.
    pub card_data_root: Arc<Option<PathBuf>>,
    /// Reader for the published local matchup catalog.
    pub matchup_card_reader: Option<Arc<dyn MatchupCardReader<CardDocumentView>>>,
    // Future fields land alongside the routes that need them:
    //   pub fantasy_db: Arc<FantasyDb>,                 // King.9
    //   pub group_db: Arc<GroupDb>,                     // King.8
    //   pub cache: Arc<moka::sync::Cache<_, _>>,        // King.2
}

impl WebState {
    async fn hydrated_player(&self, id: PlayerId, surface: &str) -> StatsRepository {
        let mut local = self.repo.read().await.snapshot_player(id);
        if let Err(error) = self.career_stats().hydrate(&mut local, id) {
            eprintln!(
                "warn: {surface} career fan-out for pid={} failed: {error}; using loaded seasons",
                id.0
            );
        }
        local
    }

    pub(crate) async fn player_card(
        &self,
        id: PlayerId,
        season: Season,
        season_type: SeasonType,
        surface: &str,
    ) -> Option<PlayerCardView> {
        let local = self.hydrated_player(id, surface).await;
        PlayerCardView::from_repository(&local, id, season, season_type)
    }

    pub(crate) async fn player_signals(
        &self,
        id: PlayerId,
        season: Season,
        season_type: SeasonType,
    ) -> Option<PlayerSignalsView> {
        let local = self.hydrated_player(id, "signals").await;
        let player = local.view(id, season, season_type).or_else(|| {
            let latest = local.career_all(id)?.last()?;
            local.view(id, latest.season, latest.season_type)
        })?;
        Some(PlayerSignalsView::from_player(
            PlayerSignalsView::context_for_player(&player),
            &player,
        ))
    }

    pub(crate) async fn home_leaders(
        &self,
        season: icelines_query_contract::season::Season,
        season_type: icelines_query_contract::season_stats::SeasonType,
        goalie_gp_floor: u32,
        limit: usize,
    ) -> icelines_query_contract::home::HomeLeaders {
        let repo = self.repo.read().await;
        let view = icelines_query_contract::home::HomeView::from_repository(
            &*repo,
            season,
            season_type,
            goalie_gp_floor,
            limit,
        );
        icelines_query_contract::home::HomeLeaders {
            top_skaters: view.top_skaters,
            top_goalies: view.top_goalies,
        }
    }

    pub(crate) async fn depth_rows(
        &self,
        season: icelines_query_contract::season::Season,
        season_type: icelines_query_contract::season_stats::SeasonType,
    ) -> Vec<icelines_query_contract::depth::DepthTeamStrengthRow> {
        let repo = self.repo.read().await;
        icelines_query_contract::team_depth::DepthLeagueView::pace_from_repository(
            &*repo,
            season,
            season_type,
        )
        .rows
    }

    pub(crate) async fn player_cache_context(
        &self,
        pid: icelines_domain_kit::identity::PlayerId,
        window: &icelines_query_contract::view_context::ViewWindow,
        surface: &str,
    ) -> Option<(String, Vec<String>)> {
        {
            let mut repo = self.repo.write().await;
            if let Err(e) = self.career_stats().hydrate(&mut *repo, pid) {
                eprintln!(
                    "warn: {surface} career fan-out for pid={} failed: {e}",
                    pid.0
                );
            }
        }

        let repo = self.repo.read().await;
        let identity = repo.identity(pid)?;
        let stats = repo
            .season(pid, window.season, window.season_type)
            .or_else(|| {
                repo.career_all(pid).and_then(|rows| {
                    rows.filter(|row| {
                        row.season <= window.season && row.season_type == window.season_type
                    })
                    .max_by_key(|row| row.season)
                })
            });
        let mut teams: Vec<_> = stats
            .into_iter()
            .flat_map(|stats| &stats.team_stints)
            .map(|stint| stint.team.0.clone())
            .collect();
        teams.sort();
        teams.dedup();
        Some((identity.full_name.clone(), teams))
    }

    pub(crate) fn missing_providers(&self) -> Vec<&'static str> {
        [
            ("admin_data", self.admin_data.is_some()),
            ("analytics_cache_reader", self.analytics_cache_reader.is_some()),
            ("calendar_provider", self.calendar_provider.is_some()),
            ("career_cohort_provider", self.career_cohort_provider.is_some()),
            ("career_stats_provider", self.career_stats_provider.is_some()),
            ("date_range_provider", self.date_range_provider.is_some()),
            ("fantasy_reader", self.fantasy_reader.is_some()),
            ("favorites_evidence_provider", self.favorites_evidence_provider.is_some()),
            ("game_boxscore_provider", self.game_boxscore_provider.is_some()),
            ("game_cache_loader", self.game_cache_loader.is_some()),
            ("goal_analysis_provider", self.goal_analysis_provider.is_some()),
            ("leaderboard_data_factory", self.leaderboard_data_factory.is_some()),
            ("player_awards_provider", self.player_awards_provider.is_some()),
            ("player_directory", self.player_directory.is_some()),
            ("poach_store", self.poach_store.is_some()),
            ("rinkcraft_reader", self.rinkcraft_reader.is_some()),
            ("scoring_reader", self.scoring_reader.is_some()),
            ("streak_provider", self.streak_provider.is_some()),
            ("transaction_provider", self.transaction_provider.is_some()),
        ]
        .into_iter()
        .filter_map(|(name, provided)| (!provided).then_some(name))
        .collect()
    }

    pub(crate) fn fantasy_reader(&self) -> Arc<WebFantasyReader> {
        self.fantasy_reader
            .clone()
            .expect("router requires fantasy_reader")
    }

    pub(crate) fn admin_data(&self) -> &WebAdminData {
        self.admin_data
            .as_deref()
            .expect("router requires admin_data")
    }

    pub(crate) fn game_cache_loader(&self) -> &dyn GameCacheLoader {
        self.game_cache_loader
            .as_deref()
            .expect("router requires game_cache_loader")
    }

    pub(crate) fn awards(&self) -> &dyn PlayerAwardsProvider {
        self.player_awards_provider
            .as_deref()
            .expect("router requires player_awards_provider")
    }

    pub(crate) fn rinkcraft_reader(&self) -> Arc<WebRinkcraftReader> {
        self.rinkcraft_reader
            .clone()
            .expect("router requires rinkcraft_reader")
    }

    pub(crate) fn poach_store(&self) -> &dyn PoachStore {
        self.poach_store
            .as_deref()
            .expect("router requires poach_store")
    }

    pub(crate) fn scoring(&self) -> &WebScoringReader {
        self.scoring_reader
            .as_deref()
            .expect("router requires scoring_reader")
    }

    pub(crate) fn favorites_evidence(&self) -> Arc<dyn FavoritesEvidence<SkaterNightLine>> {
        self.favorites_evidence_provider
            .clone()
            .expect("router requires favorites_evidence_provider")
    }

    pub(crate) fn goal_analysis(&self) -> Arc<dyn GoalAnalysisProvider> {
        self.goal_analysis_provider
            .clone()
            .expect("router requires goal_analysis_provider")
    }

    pub(crate) fn matchup_card_reader(&self) -> Option<Arc<dyn MatchupCardReader<CardDocumentView>>> {
        self.matchup_card_reader.clone()
    }

    pub(crate) fn leaderboard_data(&self) -> Box<dyn DataProvider + Send> {
        self.leaderboard_data_factory
            .expect("router requires leaderboard_data_factory")()
    }

    pub(crate) fn analytics_cache(&self) -> &dyn AnalyticsCacheReader {
        self.analytics_cache_reader
            .as_deref()
            .expect("router requires analytics_cache_reader")
    }

    pub(crate) fn career_stats(&self) -> &dyn CareerStatsProvider<RepoError> {
        self.career_stats_provider
            .as_deref()
            .expect("router requires career_stats_provider")
    }

    pub(crate) fn game_boxscores(&self) -> &dyn GameBoxscoreProvider {
        self.game_boxscore_provider
            .as_deref()
            .expect("router requires game_boxscore_provider")
    }

    pub(crate) fn streaks(&self) -> &dyn StreakProvider {
        self.streak_provider
            .as_deref()
            .expect("router requires streak_provider")
    }

    pub(crate) fn players(&self) -> &dyn PlayerDirectory {
        self.player_directory
            .as_deref()
            .expect("router requires player_directory")
    }

    pub(crate) fn load_transactions(&self, season: &str) -> anyhow::Result<Vec<Transaction>> {
        self.transaction_provider
            .as_deref()
            .expect("router requires transaction_provider")
            .load_transactions(season)
    }

    pub(crate) fn pre_nhl_stints(&self, id: u32) -> Vec<CareerStint> {
        self.career_cohorts()
            .player_history(id)
            .as_ref()
            .map(extract_pre_nhl_stints)
            .unwrap_or_default()
    }

    pub(crate) fn career_cohorts(&self) -> &dyn CareerCohortProvider {
        self.career_cohort_provider
            .as_deref()
            .expect("router requires career_cohort_provider")
    }

    pub(crate) fn date_ranges(&self) -> &dyn icelines_source_contract::date_range::DateRangeProvider {
        self.date_range_provider
            .as_deref()
            .expect("router requires date_range_provider")
    }

    pub(crate) fn calendar(&self) -> &dyn CalendarProvider {
        self.calendar_provider
            .as_deref()
            .expect("router requires calendar_provider")
    }

    /// Construct a WebState with an empty repository and default
    /// (current-season, regular) config. King.1.5 wires this from
    /// `commands::serve::run`, populating the repo via the existing
    /// `stats_loader::load_into_repo` path and overriding `config`
    /// with the user's `~/.icelines/config.toml` values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Construct from an already-built repository (handy for tests
    /// and for the future serve driver that loads a fixture).
    pub fn with_repo(repo: StatsRepository) -> Self {
        Self {
            repo: Arc::new(RwLock::new(repo)),
            config: Arc::new(RwLock::new(WebConfig::default())),
            leaderboard_query: None,
            leaderboard_data_factory: None,
            transaction_provider: None,
            game_boxscore_provider: None,
            streak_provider: None,
            player_awards_provider: None,
            player_directory: None,
            fantasy_reader: None,
            admin_data: None,
            game_cache_loader: None,
            favorites_evidence_provider: None,
            poach_store: None,
            rinkcraft_reader: None,
            scoring_reader: None,
            records_provider: None,
            analytics_cache_reader: None,
            career_cohort_provider: None,
            career_stats_provider: None,
            calendar_provider: None,
            date_range_provider: None,
            snapshots_root: Arc::new(None),
            card_data_root: Arc::new(None),
            matchup_card_reader: None,
            goal_analysis_root: Arc::new(None),
            goal_analysis_live: false,
            goal_analysis_provider: None,
        }
    }

    /// Construct with both repo and explicit config. The serve driver
    /// (King.1.5) uses this to inject the user's active-season choice.
    pub fn with_repo_and_config(repo: StatsRepository, config: WebConfig) -> Self {
        Self {
            repo: Arc::new(RwLock::new(repo)),
            config: Arc::new(RwLock::new(config)),
            leaderboard_query: None,
            leaderboard_data_factory: None,
            transaction_provider: None,
            game_boxscore_provider: None,
            streak_provider: None,
            player_awards_provider: None,
            player_directory: None,
            fantasy_reader: None,
            admin_data: None,
            game_cache_loader: None,
            favorites_evidence_provider: None,
            poach_store: None,
            rinkcraft_reader: None,
            scoring_reader: None,
            records_provider: None,
            analytics_cache_reader: None,
            career_cohort_provider: None,
            career_stats_provider: None,
            calendar_provider: None,
            date_range_provider: None,
            snapshots_root: Arc::new(None),
            card_data_root: Arc::new(None),
            matchup_card_reader: None,
            goal_analysis_root: Arc::new(None),
            goal_analysis_live: false,
            goal_analysis_provider: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// l0_web_state_is_send_sync
    /// — axum requires the router state to be `Clone + Send + Sync +
    ///   'static`. Today's empty `WebState` is trivially Send+Sync.
    ///   King.1.2 may add the repo and must preserve this property —
    ///   if this test fails after a field is added, the new field is
    ///   not Send+Sync and the spec's concurrency-model decision needs
    ///   revisiting.
    #[test]
    fn l0_web_state_is_send_sync() {
        fn assert_send_sync<T: Send + Sync + 'static>() {}
        assert_send_sync::<WebState>();
    }

    /// l0_web_state_is_clone
    /// — axum's State extractor calls `Clone::clone` per request. The
    ///   struct must remain cheap to clone (Arc bumps only) as fields
    ///   are added. If a non-Arc field lands, this test still passes
    ///   but the per-request cost grows — reviewers should catch it.
    #[test]
    fn l0_web_state_is_clone() {
        fn assert_clone<T: Clone>() {}
        assert_clone::<WebState>();
    }

    /// l0_repo_clone_bumps_arc_strong_count
    /// — King.1.2 fence: cloning WebState should NOT clone the
    ///   `StatsRepository` itself (which is expensive — millions of
    ///   stat rows). It should only bump the `Arc` strong count.
    ///   If a future refactor accidentally swaps Arc<RwLock> for an
    ///   owned RwLock, the per-request cost explodes and this test
    ///   catches it.
    #[test]
    fn l0_repo_clone_bumps_arc_strong_count() {
        let state = WebState::new();
        let strong_before = std::sync::Arc::strong_count(&state.repo);
        let _clone = state.clone();
        let strong_after = std::sync::Arc::strong_count(&state.repo);
        assert_eq!(
            strong_after,
            strong_before + 1,
            "WebState::clone must bump the repo Arc by exactly one (cheap clone, no deep copy)"
        );
    }

    #[tokio::test]
    async fn player_hydration_releases_the_shared_repo_before_calling_the_provider() {
        use icelines_query_contract::career_history::CareerStatsSink;

        struct LockCheckingProvider(Arc<RwLock<StatsRepository>>);

        impl CareerStatsProvider<RepoError> for LockCheckingProvider {
            fn hydrate(
                &self,
                _sink: &mut dyn CareerStatsSink<Error = RepoError>,
                _id: PlayerId,
            ) -> anyhow::Result<usize> {
                assert!(self.0.try_write().is_ok());
                Ok(0)
            }
        }

        let mut state = WebState::new();
        state.career_stats_provider = Some(Arc::new(LockCheckingProvider(state.repo.clone())));
        let id = PlayerId(8478402);
        let season = Season(20242025);
        assert!(state
            .player_card(id, season, SeasonType::Regular, "player test")
            .await
            .is_none());
        assert!(state
            .player_signals(id, season, SeasonType::Regular)
            .await
            .is_none());
    }

    /// l0_repo_concurrent_reads_dont_block_each_other
    /// — Spec's "Lock discipline" rule: reads take `repo.read()`
    ///   (concurrent, non-blocking). Two simultaneous readers must
    ///   coexist. If the type is ever changed to `Mutex<>` (which
    ///   serializes reads), this fails.
    #[tokio::test]
    async fn l0_repo_concurrent_reads_dont_block_each_other() {
        let state = WebState::new();
        let r1 = state.repo.read().await;
        // A second read should also succeed; if RwLock is misused
        // (downgraded to Mutex), this would deadlock the test.
        let r2 = state.repo.read().await;
        // Both guards live, both can read.
        assert_eq!(r1.resident_windows(), 0);
        assert_eq!(r2.resident_windows(), 0);
    }

    /// l0_repo_concurrent_reads_dont_block_across_tasks
    /// — King.1.x patch (bench review): the previous test ran two
    ///   `.read().await` calls sequentially on a single task, which
    ///   only proves API shape. This version spawns two concurrent
    ///   tasks each holding a read guard and asserts both make
    ///   progress within a tight bound — proving non-blocking
    ///   semantics even under interleaved scheduling. If the type is
    ///   downgraded to a serializing primitive (`Mutex`), the second
    ///   task would block on the first's guard release and the test
    ///   would still complete (eventually) but the timing assertion
    ///   would catch the regression.
    #[tokio::test]
    async fn l0_repo_concurrent_reads_dont_block_across_tasks() {
        use tokio::sync::Barrier;

        let state = WebState::new();
        // Barrier ensures both tasks have actually acquired their read
        // guards before either releases — proves true parallelism.
        let barrier = std::sync::Arc::new(Barrier::new(2));

        let s1 = state.clone();
        let b1 = barrier.clone();
        let t1 = tokio::spawn(async move {
            let _guard = s1.repo.read().await;
            b1.wait().await; // wait for t2 to also hold its guard
            std::time::Instant::now()
        });

        let s2 = state.clone();
        let b2 = barrier.clone();
        let t2 = tokio::spawn(async move {
            let _guard = s2.repo.read().await;
            b2.wait().await; // wait for t1 to also hold its guard
            std::time::Instant::now()
        });

        // Both must complete; under Mutex this barrier would
        // deadlock (only one guard at a time → second task can't
        // proceed). Wrapping in a generous timeout converts a true
        // deadlock from CI hang to a clear test failure.
        let result =
            tokio::time::timeout(std::time::Duration::from_secs(5), futures_join(t1, t2)).await;
        assert!(
            result.is_ok(),
            "concurrent read tasks deadlocked — RwLock semantics may have regressed to Mutex"
        );
    }

    /// Tiny helper: join two `JoinHandle`s without pulling the
    /// `futures` crate (we'd rather not bloat icelines-web's deps for
    /// one helper).
    async fn futures_join<T>(
        a: tokio::task::JoinHandle<T>,
        b: tokio::task::JoinHandle<T>,
    ) -> (
        Result<T, tokio::task::JoinError>,
        Result<T, tokio::task::JoinError>,
    ) {
        tokio::join!(a, b)
    }
}
