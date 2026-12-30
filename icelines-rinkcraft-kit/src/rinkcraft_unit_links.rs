//! Observed same-team participation and co-deployment records.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Member {
    pub player_id: u32,
    pub name: String,
    pub position: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub team_id: u64,
    pub team: String,
    pub members: Vec<Member>,
    pub seconds: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shared {
    pub team_id: u64,
    pub team: String,
    pub member: Member,
    pub seconds: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub game_id: u64,
    pub date: String,
    pub group: String,
    pub states: BTreeMap<String, u32>,
    pub unresolved_seconds: u32,
    pub units: BTreeMap<String, Vec<Unit>>,
    pub partners: Vec<Shared>,
}
