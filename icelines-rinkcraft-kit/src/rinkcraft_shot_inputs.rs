//! Decoded shot-method observations.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Counts {
    pub attempts: u32,
    pub on_goal: u32,
    pub goals: u32,
}
impl Counts {
    pub fn add(&mut self, c: &Self) {
        self.attempts += c.attempts;
        self.on_goal += c.on_goal;
        self.goals += c.goals;
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub player_id: u32,
    pub season: u32,
    pub roster_games: u32,
    pub coverage_games: u32,
    pub by_type: BTreeMap<String, Counts>,
    pub captured_at: String,
    pub source_sha256: String,
}
pub fn label(key: &str) -> Option<&'static str> {
    Some(match key {
        "wrist" => "Wrist shot",
        "snap" => "Snap shot",
        "slap" => "Slap shot",
        "backhand" => "Backhand",
        "tip-in" => "Tip-in",
        "deflected" => "Deflection",
        "wrap-around" => "Wraparound",
        "bat" => "Bat shot",
        "poke" => "Poke shot",
        "between-legs" => "Between legs",
        "cradle" => "Cradle",
        _ => return None,
    })
}
