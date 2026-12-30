//! Observed seasonal counts and provenance used by achievement rules.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerInput {
    pub player_id: u32,
    pub name: String,
    pub group: String,
    pub games: u32,
    pub counts: BTreeMap<String, f64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Input {
    pub season: u32,
    pub players: Vec<PlayerInput>,
    pub source_urls: Vec<String>,
    pub source_sha256: String,
}
