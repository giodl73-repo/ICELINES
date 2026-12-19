//! Boxscore inputs for game detail views.

use std::{future::Future, pin::Pin};

pub use icelines_domain_kit::game_boxscore::{
    GameBoxscoreInput, GameGoalInput, GameGoalieInput, GameSkaterInput,
};

pub type BoxscoreResponse<'a> =
    Pin<Box<dyn Future<Output = Result<GameBoxscoreInput, String>> + Send + 'a>>;

pub trait GameBoxscoreProvider: Send + Sync {
    fn fetch_boxscore(&self, game_id: u64) -> BoxscoreResponse<'_>;
}
