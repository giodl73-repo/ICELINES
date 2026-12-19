//! Local snapshot and evidence adapter for Rinkcraft profiles.

use std::path::{Path, PathBuf};

use icelines_core::{
    model::Season,
    season_stats::SeasonType,
    stats_repository::StatsRepository,
};
use icelines_query_contract::rinkcraft::RinkcraftReader;
use icelines_query_contract::rinkcraft_history::NumericalHistory;
use icelines_query_contract::rinkcraft_profile::{
    build_rinkcraft_stat_profile, RinkcraftProfileRequest, RinkcraftStatProfile,
};
use icelines_query_contract::rinkcraft_character::CharacterCatalog;

pub struct LocalRinkcraftReader;

impl RinkcraftReader for LocalRinkcraftReader {
    type Repository = StatsRepository;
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
        mut repo: StatsRepository,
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
        let sources = crate::rinkcraft_profile::hydrate_profile_reports(
            &mut repo,
            req.player_id,
            req.season_type,
            req.first_season,
            req.last_season,
            &store,
        )?;
        let mut profile = build_rinkcraft_stat_profile(&repo, req)?;
        profile.source_windows = sources;
        crate::rinkcraft_profile::attach_attribute_seasons(&mut profile, &store)?;
        if req.season_type == SeasonType::Regular {
            if let Some(path) = std::env::var_os("ICELINES_RINKCRAFT_HISTORY")
                .or_else(|| std::env::var_os("ICELINES_RINKCRAFT_NUMBERS"))
            {
                let history = crate::rinkcraft_history::load(std::path::Path::new(&path))?;
                let ceiling = character_season
                    .map(|s| s.0)
                    .or(req.last_season.map(|s| s.0))
                    .unwrap_or(icelines_core::CURRENT_SEASON);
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
                    .unwrap_or(Season(icelines_core::CURRENT_SEASON));
                profile.character_sheet = catalog
                    .sheet(req.player_id, season)
                    .map_err(anyhow::Error::msg)?;
            }
        }
        crate::rinkcraft_profile::attach_configured_stat_attributes(&mut profile);
        Ok(profile)
    }
}
