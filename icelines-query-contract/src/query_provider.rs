//! Shared query data-provider interface and records.

use crate::career_history::CareerHistory;
use chrono::NaiveDate;

/// Constructs a provider for a single query request.
pub type DataProviderFactory = fn() -> Box<dyn DataProvider + Send>;

/// Where the planner asks the surface to ensure data is local.
/// Surfaces yield `FetchEvent`s as work progresses; the library
/// never writes to stdout/stderr.
pub trait DataProvider {
    /// Ensure the data described in `req` is available locally.
    /// Implementations stream `FetchEvent`s via `events`. Returns
    /// `Ok(())` once everything is ensured; `Err(...)` if a fetch
    /// fails or the user passed `--no-fetch` and data is missing.
    fn ensure(
        &self,
        req: &PlanRequirement,
        events: &mut dyn FnMut(FetchEvent),
    ) -> Result<(), FetchError>;

    /// A.2 — fetch per-game stat lines for one player in one
    /// season. Returns the lines sorted ascending by date.
    /// Returns an empty Vec when the player has no boxscore data
    /// in this season (or the season isn't eligible — pre-2021-22
    /// where Foster +3 boxscore persistence doesn't cover).
    ///
    /// Implementations should consult the `BoxscoreIndex` first;
    /// fall back to lazy boxscore parse if the index hasn't been
    /// built yet for this season.
    fn fetch_game_lines(&self, player_id: u32, season: u32) -> Vec<GameStatLine> {
        // Default: no data. Implementations override.
        let _ = (player_id, season);
        Vec::new()
    }

    /// A.4 — fetch the player's cross-league career history
    /// (`CareerHistory` from `crate::career_history`).
    /// Returns `None` when the player has no career-history
    /// record locally (Phase Calder cache miss). Implementations
    /// should serve from the `~/.icelines/career_history.json`
    /// cache; on-demand landing fetch is a follow-on commit.
    fn fetch_career_history(&self, player_id: u32) -> Option<CareerHistory> {
        let _ = player_id;
        None
    }
}

/// What data the plan needs to run. Computed by
/// `QueryPlan::requirements()` (planner) and consumed by
/// `DataProvider::ensure` (surface).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanRequirement {
    pub seasons_needed: Vec<u32>,
    pub reports_needed: Vec<&'static str>,
    pub boxscore_seasons_needed: Vec<u32>,
    pub boxscore_date_range: Option<DateRange>,
    pub career_pids_needed: Vec<u32>,
    pub eligible_for_strict: StrictEligibility,
}

/// Inclusive date range (`start..=end`), serialized as ISO-8601
/// strings so the IR is wire-stable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateRange {
    pub start: String,
    pub end: String,
}

/// Whether the plan can satisfy each `StrictMode` level.
/// Computed during `requirements()`; checked between
/// requirements computation and the first fetch (R12 — strict
/// rejects pre-materialize).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StrictEligibility {
    pub all_seasons_have_boxscores: bool,
    pub all_pids_have_career_history: bool,
    /// Seasons that would emit `[fallback: <season>]` markers.
    pub fallback_seasons: Vec<u32>,
}

impl StrictEligibility {
    /// True iff the plan satisfies the given strict mode without
    /// producing any partial markers. The check fires BEFORE any
    /// fetch — strict-violating plans error out before network I/O.
    pub fn satisfies(&self, mode: StrictMode) -> bool {
        match mode {
            StrictMode::Off => true,
            StrictMode::RejectPartialSeasons => self.fallback_seasons.is_empty(),
            StrictMode::RejectPartialWindows => true, // checked at materialize
            StrictMode::RejectAll => self.fallback_seasons.is_empty(),
        }
    }
}

/// Streaming progress events from `DataProvider::ensure`. The
/// surface renders these — CLI prints stderr banners; web pushes
/// SSE; TUI updates a sync banner widget. The library never writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchEvent {
    Started { units: u32, label: String },
    Progress { done: u32, total: u32 },
    Complete,
    Failed { reason: String },
}

#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
pub enum FetchError {
    #[error("data missing for {what} and --no-fetch is set")]
    DataMissingNoFetch { what: String },

    #[error("fetch failed: {reason}")]
    FetchFailed { reason: String },

    #[error("strict mode {mode:?} rejects this plan: {reason}")]
    StrictRejected { mode: StrictMode, reason: String },
}

/// One per-game stat line for one player. icelines-fetch produces
/// these from `SkaterLine` + the boxscore game date when building
/// a `BoxscoreIndex`. Sorted ascending by date.
#[derive(Debug, Clone, PartialEq)]
pub struct GameStatLine {
    pub player_id: u32,
    pub date: NaiveDate,
    pub game_id: u64,
    pub team_abbrev: String,
    pub goals: u32,
    pub assists: u32,
    pub plus_minus: i32,
    pub sog: u32,
    pub hits: u32,
    pub blocked_shots: u32,
    pub takeaways: u32,
    pub giveaways: u32,
    pub pim: u32,
    pub toi_seconds: u32,
}

/// Whether to reject queries whose plan would produce partial
/// answers (fallback seasons or short windows). Off by default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StrictMode {
    #[default]
    Off,
    /// Any season that would emit `[fallback: <season>]` errors.
    RejectPartialSeasons,
    /// Any window emitting `[short-window: Ng]` errors.
    RejectPartialWindows,
    /// Both.
    RejectAll,
}
