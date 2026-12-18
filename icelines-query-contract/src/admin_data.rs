//! Storage operations used by the local admin routes.

use std::path::Path;

use crate::{data_status::DataStatusView, snapshot::SnapshotView, view_context::ViewContext};

pub enum SnapshotActivationError {
    Read(String),
    Activate(String),
}

pub trait AdminData: Send + Sync {
    fn data_status(
        &self,
        root: &Path,
        context: ViewContext,
        shard: Option<String>,
        stale_only: bool,
    ) -> Result<DataStatusView, String>;
    fn data_target_exists(&self, root: &Path, target: &str) -> Result<bool, String>;
    fn snapshots(
        &self,
        context: ViewContext,
        selected: Option<&str>,
    ) -> Result<SnapshotView, String>;
    fn activate_snapshot(&self, name: &str) -> Result<bool, SnapshotActivationError>;
    fn delete_snapshot(&self, name: &str) -> Result<(), String>;
    fn has_bundle(&self, season: &str) -> bool;
    fn write_bundle(&self, directory: &Path, season: &str) -> Result<(), String>;
}
