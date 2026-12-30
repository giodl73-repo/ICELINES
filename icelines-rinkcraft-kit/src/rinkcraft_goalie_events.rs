//! Decoded public feed records for goalie actions.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Goalie {
    pub player_id: u64,
    pub name: String,
    pub team_id: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub game_id: u64,
    pub event_id: u64,
    pub player_id: u64,
    pub team_id: u64,
    pub period: u64,
    pub time_in_period: String,
    pub kind: String,
    pub penalty_description: Option<String>,
    /// Temporal context only, not possession or causation.
    pub following_opponent_attempt: Option<Attempt>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Attempt {
    pub event_id: u64,
    pub kind: String,
    pub seconds_after: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Game {
    pub game_id: u64,
    pub goalies_on_roster: Vec<Goalie>,
    pub events: Vec<Event>,
}
