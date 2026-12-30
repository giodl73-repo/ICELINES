use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Stable NHL player ID. The natural primary key — unique across
/// trades, retirements, name changes.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct PlayerId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum PlayerIdError {
    #[error("player id must be non-zero")]
    Zero,
}

impl PlayerId {
    pub fn try_new(value: u32) -> Result<Self, PlayerIdError> {
        if value == 0 {
            Err(PlayerIdError::Zero)
        } else {
            Ok(Self(value))
        }
    }
}

impl std::fmt::Display for PlayerId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// NHL game id (e.g. 2025020001 = 2025-26 regular season game 1).
/// Phase Foster — used by `EntityRef::Game` and `DataStore::load_boxscore`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GameId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum GameIdError {
    #[error("game id must be non-zero")]
    Zero,
}

impl GameId {
    pub fn try_new(value: u64) -> Result<Self, GameIdError> {
        if value == 0 {
            Err(GameIdError::Zero)
        } else {
            Ok(Self(value))
        }
    }
}

impl std::fmt::Display for GameId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
