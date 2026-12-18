//! Source-backed projections for Rinkcraft profiles and comparison routes.

use std::path::{Path, PathBuf};

use icelines_domain_kit::season::Season;

pub trait RinkcraftReader: Send + Sync {
    type Repository;
    type Request;
    type Profile;
    type Characters;
    type History;

    fn character_catalog(&self, path: &Path) -> Result<Self::Characters, String>;
    fn numerical_history(&self, path: &Path) -> anyhow::Result<Self::History>;
    fn profile(
        &self,
        repository: Self::Repository,
        request: Self::Request,
        snapshots_root: Option<PathBuf>,
        character_season: Option<Season>,
    ) -> anyhow::Result<Self::Profile>;
}
