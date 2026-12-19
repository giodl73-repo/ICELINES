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

pub(crate) fn assemble_fantasy_today(
    request: icelines_fetch::fantasy_today_service::FantasyTodayAssemblyRequest,
) -> Result<
    icelines_query_contract::fantasy_today::FantasyTodayV2View,
    icelines_fetch::fantasy_today_service::FantasyTodayAssemblyError,
> {
    icelines_fetch::fantasy_today_service::assemble_fantasy_today_with(request, new_repository)
}

pub(crate) fn assemble_fantasy_readiness(
    request: icelines_fetch::fantasy_readiness_service::FantasyReadinessAssemblyRequest,
) -> Result<icelines_query_contract::fantasy_readiness::FantasyReadinessView, String> {
    icelines_fetch::fantasy_readiness_service::assemble_fantasy_readiness_using(request, assemble_fantasy_today)
}

pub(crate) fn assemble_fantasy_week_plan_from_sources(
    request: icelines_fetch::fantasy_today_service::FantasyTodayAssemblyRequest,
) -> Result<
    icelines_query_contract::fantasy_pickup_sequence::FantasyPickupSequenceView,
    icelines_fetch::fantasy_week_plan_service::FantasyWeekPlanAssemblyError,
> {
    icelines_fetch::fantasy_week_plan_service::assemble_fantasy_week_plan_using(request, assemble_fantasy_today)
}
