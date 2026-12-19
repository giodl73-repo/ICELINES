//! Composition of the CLI's in-memory statistics repository.

use icelines_core::stats_repository::StatsRepository;
use icelines_fetch::{
    snapshot::SnapshotStore,
    stats_loader::{load_stats_with, LoadError, StatsLoadOutcome},
};
use icelines_query_contract::{season::Season, season_stats::SeasonType};

pub(crate) type LoadOutcome = StatsLoadOutcome<StatsRepository>;

pub(crate) fn new_repository() -> StatsRepository {
    StatsRepository::with_lru_cap(80)
}

pub(crate) fn load_into_repo(
    season: Season,
    season_type: SeasonType,
    store: &SnapshotStore,
) -> Result<LoadOutcome, LoadError> {
    load_stats_with(season, season_type, store, new_repository)
}
