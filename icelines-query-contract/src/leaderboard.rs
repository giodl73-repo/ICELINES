//! Filter preparation and evaluation at the leaderboard boundary.

use chrono::NaiveDate;

use crate::{player_read::PlayerRead, query_provider::DataProvider};

pub type PrepareLeaderboardFilters = fn(&[String]) -> LeaderboardFilters;

pub struct LeaderboardFilters {
    pub prepared: Vec<Box<dyn LeaderboardFilter>>,
    pub legacy: Vec<String>,
    pub errors: Vec<String>,
}

pub trait LeaderboardFilter: Send + Sync {
    fn matches(
        &self,
        player: &PlayerRead<'_>,
        provider: &dyn DataProvider,
        season: u32,
        today: NaiveDate,
    ) -> bool;
}
