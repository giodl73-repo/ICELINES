//! Local storage adapter for the data and snapshot control surfaces.

use crate::{
    bundled,
    datastore::DataStore,
    manifest::{DataKey, DataKind},
    snapshot::SnapshotStore,
};
use icelines_core::{DataStatusEntryInput, DataStatusView, SnapshotEntryInput, SnapshotView};
use icelines_query_contract::{
    admin_data::{AdminData, SnapshotActivationError},
    view_context::ViewContext,
};
use std::path::Path;

pub struct LocalAdminData;

impl AdminData for LocalAdminData {
    type DataStatus = DataStatusView;
    type Snapshots = SnapshotView;

    fn data_status(
        &self,
        data_root: &Path,
        context: ViewContext,
        shard: Option<String>,
        stale_only: bool,
    ) -> Result<DataStatusView, String> {
        let kind_filter = shard.as_deref().map(parse_kind).transpose()?;
        let rows = if data_root.join("manifest").is_dir() {
            let store = match DataStore::open(data_root) {
                Ok(store) => store,
                Err(err) => return Err(format!("open DataStore: {err}")),
            };
            collect_data_status_rows(&store, kind_filter, stale_only)
        } else {
            Vec::new()
        };
        Ok(DataStatusView::from_entries(
            context,
            data_root.display().to_string(),
            shard,
            stale_only,
            rows,
        ))
    }

    fn data_target_exists(&self, root: &Path, target: &str) -> Result<bool, String> {
        let store = DataStore::open(root).map_err(|err| format!("open DataStore: {err}"))?;
        Ok(DataKind::all().iter().any(|kind| {
            store
                .manifest()
                .list(*kind)
                .iter()
                .any(|entry| short_key(&entry.key) == target)
        }))
    }

    fn snapshots(
        &self,
        context: ViewContext,
        selected: Option<&str>,
    ) -> Result<SnapshotView, String> {
        let store = SnapshotStore::new(SnapshotStore::default_root());
        let manifest = match store.load_manifest() {
            Ok(manifest) => manifest,
            Err(err) => return Err(format!("loading snapshot manifest: {err}")),
        };
        Ok(SnapshotView::from_entries(
            context,
            manifest.active,
            manifest
                .snapshots
                .into_iter()
                .map(|entry| SnapshotEntryInput {
                    name: entry.name,
                    season: entry.season,
                    tier: format!("{:?}", entry.tier),
                    date: entry.date,
                    created_at: entry.created_at,
                    parent_key: entry.parent_key,
                    file_count: entry.file_count,
                    sealed: entry.sealed,
                })
                .collect(),
            selected,
        ))
    }

    fn activate_snapshot(&self, name: &str) -> Result<bool, SnapshotActivationError> {
        let store = SnapshotStore::new(SnapshotStore::default_root());
        let before = store
            .load_manifest()
            .map_err(|err| {
                SnapshotActivationError::Read(format!("loading snapshot manifest: {err}"))
            })?
            .active;
        store.set_active(name).map_err(|err| {
            SnapshotActivationError::Activate(format!("activating snapshot '{name}': {err}"))
        })?;
        Ok(before.as_deref() != Some(name))
    }

    fn delete_snapshot(&self, name: &str) -> Result<(), String> {
        SnapshotStore::new(SnapshotStore::default_root())
            .delete(name)
            .map_err(|err| err.to_string())
    }

    fn has_bundle(&self, season: &str) -> bool {
        bundled::BUNDLED_SEASONS.contains(&season)
    }

    fn write_bundle(&self, directory: &Path, season: &str) -> Result<(), String> {
        bundled::write_bundled_season_files(directory, season)
    }
}

fn collect_data_status_rows(
    store: &DataStore,
    kind_filter: Option<DataKind>,
    stale_only: bool,
) -> Vec<DataStatusEntryInput> {
    let clock = icelines_core::freshness::SystemClock;
    let kinds: Vec<DataKind> = match kind_filter {
        Some(kind) => vec![kind],
        None => DataKind::all().to_vec(),
    };
    let mut rows = Vec::new();
    for kind in kinds {
        for entry in store.manifest().list(kind) {
            if stale_only && !entry.freshness.is_stale(&clock) {
                continue;
            }
            rows.push(DataStatusEntryInput {
                source: entry.freshness.source,
                kind: format!("{kind:?}"),
                key: short_key(&entry.key),
                freshness: entry.freshness,
            });
        }
    }
    rows
}

fn parse_kind(value: &str) -> Result<DataKind, String> {
    Ok(match value.to_ascii_lowercase().as_str() {
        "bios" => DataKind::Bios,
        "stats" => DataKind::Stats,
        "goalie_stats" | "goalies" => DataKind::GoalieStats,
        "transactions" => DataKind::Transactions,
        "boxscore" | "boxscores" => DataKind::Boxscore,
        "career_history" | "career" => DataKind::CareerHistory,
        "schedule" => DataKind::Schedule,
        "score" | "scores" => DataKind::Score,
        "playoff_bracket" | "playoffs" => DataKind::PlayoffBracket,
        other => {
            return Err(format!(
                "unknown shard '{other}' - valid: bios, stats, goalie_stats, transactions, boxscore, career_history, schedule, score, playoff_bracket"
            ));
        }
    })
}

fn short_key(key: &DataKey) -> String {
    match key {
        DataKey::Season(season) => season.as_str(),
        DataKey::SeasonType(season, season_type) => {
            format!("{}/{}", season.as_str(), season_type.label())
        }
        DataKey::Game(game) => format!("game:{}", game.0),
        DataKey::Date(date) => date.clone(),
        DataKey::Player(player) => format!("player:{}", player.0),
        DataKey::Global => "<global>".to_string(),
    }
}
