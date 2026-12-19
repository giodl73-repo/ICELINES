//! Local snapshot and evidence adapter for Rinkcraft profiles.

use std::path::{Path, PathBuf};

#[cfg(any(test, feature = "repository-compat"))]
pub use crate::stats_loader::repository_compat::LocalRinkcraftReader;
use icelines_domain_kit::season::{Season, SeasonType, CURRENT_SEASON};
use icelines_query_contract::rinkcraft::{RinkcraftProfileSeed, RinkcraftReader};
use icelines_query_contract::rinkcraft_character::CharacterCatalog;
use icelines_query_contract::rinkcraft_history::NumericalHistory;
use icelines_query_contract::rinkcraft_profile::{
    build_rinkcraft_stat_profile, RinkcraftProfileRepository, RinkcraftProfileRequest,
    RinkcraftStatProfile,
};
use icelines_query_contract::roster_stats::{RepoError, RosterStatsSink};

pub struct SnapshotRinkcraftReader<R> {
    create_repository: fn() -> R,
}

impl<R> SnapshotRinkcraftReader<R> {
    pub fn new(create_repository: fn() -> R) -> Self {
        Self { create_repository }
    }
}

impl<R> RinkcraftReader for SnapshotRinkcraftReader<R>
where
    R: RinkcraftProfileRepository + RosterStatsSink<Error = RepoError>,
{
    type Repository = RinkcraftProfileSeed;
    type Request = RinkcraftProfileRequest;
    type Profile = RinkcraftStatProfile;
    type Characters = CharacterCatalog;
    type History = NumericalHistory;

    fn character_catalog(&self, path: &Path) -> Result<Self::Characters, String> {
        crate::rinkcraft_character::load_character_catalog(path)
    }

    fn numerical_history(&self, path: &Path) -> anyhow::Result<Self::History> {
        crate::rinkcraft_history::load(path)
    }

    fn profile(
        &self,
        seed: RinkcraftProfileSeed,
        req: RinkcraftProfileRequest,
        root: Option<PathBuf>,
        character_season: Option<Season>,
    ) -> anyhow::Result<RinkcraftStatProfile> {
        let mut repo = (self.create_repository)();
        if let Some(identity) = seed.identity {
            repo.write_identity(identity)?;
            for season in seed.seasons {
                repo.write_season(season)?;
            }
        }
        self.profile_with_repository(repo, req, root, character_season)
    }
}

impl<R> SnapshotRinkcraftReader<R>
where
    R: RinkcraftProfileRepository + RosterStatsSink<Error = RepoError>,
{
    pub(crate) fn profile_with_repository(
        &self,
        mut repo: R,
        req: RinkcraftProfileRequest,
        root: Option<PathBuf>,
        character_season: Option<Season>,
    ) -> anyhow::Result<RinkcraftStatProfile> {
        let root = root.unwrap_or_else(crate::snapshot::SnapshotStore::default_root);
        let store = crate::snapshot::SnapshotStore::new(root);
        crate::stats_loader::load_player_career_into_repo_with_store(
            &mut repo,
            req.player_id,
            &store,
        )?;
        let sources = crate::rinkcraft_profile::hydrate_profile_reports_with(
            &mut repo,
            req.player_id,
            req.season_type,
            req.first_season,
            req.last_season,
            &store,
            self.create_repository,
        )?;
        let mut profile = build_rinkcraft_stat_profile(&repo, req)?;
        profile.source_windows = sources;
        crate::rinkcraft_profile::attach_attribute_seasons_with(
            &mut profile,
            &store,
            self.create_repository,
        )?;
        if req.season_type == SeasonType::Regular {
            if let Some(path) = std::env::var_os("ICELINES_RINKCRAFT_HISTORY")
                .or_else(|| std::env::var_os("ICELINES_RINKCRAFT_NUMBERS"))
            {
                let history = crate::rinkcraft_history::load(std::path::Path::new(&path))?;
                let ceiling = character_season
                    .map(|s| s.0)
                    .or(req.last_season.map(|s| s.0))
                    .unwrap_or(CURRENT_SEASON);
                let ceiling = ceiling.min(req.last_season.map(|s| s.0).unwrap_or(ceiling));
                profile.numerical_history = history
                    .card(
                        req.player_id.0,
                        req.first_season.map(|s| s.0),
                        Some(ceiling),
                    )
                    .map_err(anyhow::Error::msg)?;
                let selected = history
                    .snapshot(
                        req.player_id.0,
                        req.first_season.map(|s| s.0),
                        Some(ceiling),
                        character_season.map(|s| s.0),
                    )
                    .map_err(anyhow::Error::msg)?;
                profile.numerical_evidence = selected.card;
                profile.numerical_snapshot = Some(selected.selection);
            }
        }
        if let Some(path) = std::env::var_os("ICELINES_RINKCRAFT_SHEETS") {
            if let Ok(catalog) =
                crate::rinkcraft_character::load_character_catalog(std::path::Path::new(&path))
            {
                let season = character_season
                    .or(req.last_season)
                    .or(profile.latest_available.as_ref().map(|s| s.season))
                    .unwrap_or(Season(CURRENT_SEASON));
                profile.character_sheet = catalog
                    .sheet(req.player_id, season)
                    .map_err(anyhow::Error::msg)?;
            }
        }
        crate::rinkcraft_profile::attach_configured_stat_attributes(&mut profile);
        Ok(profile)
    }
}
