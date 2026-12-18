//! Storage operations used by the local admin routes.

use std::path::Path;

use crate::view_context::ViewContext;

pub enum SnapshotActivationError {
    Read(String),
    Activate(String),
}

pub trait AdminData: Send + Sync {
    type DataStatus;
    type Snapshots;

    fn data_status(
        &self,
        root: &Path,
        context: ViewContext,
        shard: Option<String>,
        stale_only: bool,
    ) -> Result<Self::DataStatus, String>;
    fn data_target_exists(&self, root: &Path, target: &str) -> Result<bool, String>;
    fn snapshots(
        &self,
        context: ViewContext,
        selected: Option<&str>,
    ) -> Result<Self::Snapshots, String>;
    fn activate_snapshot(&self, name: &str) -> Result<bool, SnapshotActivationError>;
    fn delete_snapshot(&self, name: &str) -> Result<(), String>;
    fn has_bundle(&self, season: &str) -> bool;
    fn write_bundle(&self, directory: &Path, season: &str) -> Result<(), String>;
}
