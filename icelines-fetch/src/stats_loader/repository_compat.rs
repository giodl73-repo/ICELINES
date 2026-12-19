//! Default repository composition for existing callers.

use icelines_core::stats_repository::StatsRepository;
use icelines_domain_kit::{season::Season, season_stats::SeasonType};

use super::{load_stats_with, LoadError, SnapshotStore, StatsLoadOutcome};

pub type LoadOutcome = StatsLoadOutcome<StatsRepository>;

/// Load the requested season using the standard in-memory repository.
pub fn load_into_repo(
    season: Season,
    season_type: SeasonType,
    store: &SnapshotStore,
) -> Result<LoadOutcome, LoadError> {
    // Keep room for career reads across regular seasons and playoffs.
    load_stats_with(season, season_type, store, || {
        StatsRepository::with_lru_cap(80)
    })
}
