//! Default repository composition for existing callers.

use icelines_core::stats_repository::StatsRepository;
use icelines_domain_kit::{identity::PlayerId, season::Season, season_stats::SeasonType};
use icelines_query_contract::{
    rinkcraft::RinkcraftReader,
    rinkcraft_character::CharacterCatalog,
    rinkcraft_history::NumericalHistory,
    rinkcraft_profile::{ProfileSourceWindow, RinkcraftProfileRequest, RinkcraftStatProfile},
};
use std::path::{Path, PathBuf};

use crate::rinkcraft_profile::ProfileHydrationError;
use crate::rinkcraft_reader::SnapshotRinkcraftReader;

use super::{load_stats_with, LoadError, SnapshotStore, StatsLoadOutcome};

pub type LoadOutcome = StatsLoadOutcome<StatsRepository>;

/// Load the requested season using the standard in-memory repository.
pub fn load_into_repo(
    season: Season,
    season_type: SeasonType,
    store: &SnapshotStore,
) -> Result<LoadOutcome, LoadError> {
    // Keep room for career reads across regular seasons and playoffs.
    load_stats_with(season, season_type, store, new_repository)
}

fn new_repository() -> StatsRepository {
    StatsRepository::with_lru_cap(80)
}

pub fn load_aggregate_into_repo(n: usize) -> (StatsRepository, Season) {
    crate::aggregate::load_aggregate_with(n, StatsRepository::new())
}

pub fn attach_attribute_seasons(
    profile: &mut RinkcraftStatProfile,
    store: &SnapshotStore,
) -> Result<(), LoadError> {
    crate::rinkcraft_profile::attach_attribute_seasons_with(profile, store, new_repository)
}

pub fn hydrate_profile_reports(
    repo: &mut StatsRepository,
    pid: PlayerId,
    season_type: SeasonType,
    first: Option<Season>,
    last: Option<Season>,
    store: &SnapshotStore,
) -> Result<Vec<ProfileSourceWindow>, ProfileHydrationError> {
    crate::rinkcraft_profile::hydrate_profile_reports_with(
        repo,
        pid,
        season_type,
        first,
        last,
        store,
        new_repository,
    )
}

/// Compatibility reader using the original in-memory repository.
pub struct LocalRinkcraftReader;

impl RinkcraftReader for LocalRinkcraftReader {
    type Repository = StatsRepository;
    type Request = RinkcraftProfileRequest;
    type Profile = RinkcraftStatProfile;
    type Characters = CharacterCatalog;
    type History = NumericalHistory;

    fn character_catalog(&self, path: &Path) -> Result<Self::Characters, String> {
        SnapshotRinkcraftReader::new(new_repository).character_catalog(path)
    }

    fn numerical_history(&self, path: &Path) -> anyhow::Result<Self::History> {
        SnapshotRinkcraftReader::new(new_repository).numerical_history(path)
    }

    fn profile(
        &self,
        repo: StatsRepository,
        request: RinkcraftProfileRequest,
        snapshots_root: Option<PathBuf>,
        character_season: Option<Season>,
    ) -> anyhow::Result<RinkcraftStatProfile> {
        SnapshotRinkcraftReader::new(new_repository).profile_with_repository(
            repo,
            request,
            snapshots_root,
            character_season,
        )
    }
}

pub fn assemble_fantasy_today(
    request: crate::fantasy_today_service::FantasyTodayAssemblyRequest,
) -> Result<
    icelines_query_contract::fantasy_today::FantasyTodayV2View,
    crate::fantasy_today_service::FantasyTodayAssemblyError,
> {
    crate::fantasy_today_service::assemble_fantasy_today_with(request, new_repository)
}

pub fn assemble_fantasy_readiness(
    request: crate::fantasy_readiness_service::FantasyReadinessAssemblyRequest,
) -> Result<icelines_query_contract::fantasy_readiness::FantasyReadinessView, String> {
    crate::fantasy_readiness_service::assemble_fantasy_readiness_using(request, assemble_fantasy_today)
}

pub fn assemble_fantasy_week_plan_from_sources(
    request: crate::fantasy_today_service::FantasyTodayAssemblyRequest,
) -> Result<
    icelines_query_contract::fantasy_pickup_sequence::FantasyPickupSequenceView,
    crate::fantasy_week_plan_service::FantasyWeekPlanAssemblyError,
> {
    crate::fantasy_week_plan_service::assemble_fantasy_week_plan_using(request, assemble_fantasy_today)
}
