//! Reads cached favorite-player game lines and augments career evidence.

use std::collections::BTreeMap;

use icelines_query_contract::favorites_evidence::SkaterNightLine;
use icelines_query_contract::favorites_evidence::{FavoritesEvidence, PlayerAugmentation};

use crate::{boxscore_to_night_line::extract_skater_line, nhl_api::parse_boxscore};

pub struct LocalFavoritesEvidence;

impl FavoritesEvidence<SkaterNightLine> for LocalFavoritesEvidence {
    fn skater_lines(&self, date: &str, player_ids: &[u32]) -> BTreeMap<u32, SkaterNightLine> {
        let mut lines = BTreeMap::new();
        let Some(root) = data_root_from_env().filter(|root| root.exists()) else {
            return lines;
        };
        for (game_id, raw) in cached_boxscores_for_date(&root, date) {
            let parsed = parse_boxscore(&raw, game_id);
            for &id in player_ids {
                if let std::collections::btree_map::Entry::Vacant(entry) = lines.entry(id) {
                    if let Some(line) = extract_skater_line(&parsed, id) {
                        entry.insert(line);
                    }
                }
            }
        }
        lines
    }

    fn augment_player<'a>(
        &'a self,
        display: &'a str,
        normalized: &'a str,
    ) -> PlayerAugmentation<'a> {
        Box::pin(async move {
            crate::career_landing::augment_career_history_for_player(display, normalized, true)
                .await;
        })
    }
}

fn data_root_from_env() -> Option<std::path::PathBuf> {
    std::env::var_os("ICELINES_DATA_ROOT")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE").map(|home| {
                std::path::PathBuf::from(home)
                    .join(".icelines")
                    .join("data")
            })
        })
        .or_else(|| {
            std::env::var_os("HOME").map(|home| {
                std::path::PathBuf::from(home)
                    .join(".icelines")
                    .join("data")
            })
        })
}

fn cached_boxscores_for_date(
    data_root: &std::path::Path,
    date: &str,
) -> Vec<(u64, serde_json::Value)> {
    let manifest_path = data_root
        .join("manifest")
        .join(crate::manifest::DataKind::Boxscore.shard_filename());
    let Ok(bytes) = std::fs::read(&manifest_path) else {
        return Vec::new();
    };
    let Ok(shard) = serde_json::from_slice::<crate::manifest::ShardFile>(&bytes) else {
        return Vec::new();
    };
    shard
        .datasets
        .into_iter()
        .filter_map(|entry| {
            let crate::manifest::DataKey::Game(game_id) = entry.key else {
                return None;
            };
            if !entry.path.components().any(|component| {
                component
                    .as_os_str()
                    .to_str()
                    .is_some_and(|part| part == date)
            }) {
                return None;
            }
            let bytes = std::fs::read(&entry.path).ok()?;
            let raw = serde_json::from_slice::<serde_json::Value>(&bytes).ok()?;
            Some((game_id.0, raw))
        })
        .collect()
}
