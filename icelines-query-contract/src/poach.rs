//! Watch rules, watchlist membership, and imported roster reads for Poach.

pub struct FantasyRosterKeys {
    pub all_rostered: Vec<String>,
    pub user_rostered: Vec<String>,
}

pub trait PoachStore<WatchRule>: Send + Sync {
    fn watch_rules(&self) -> Vec<WatchRule>;
    fn watchlist_player_keys(&self) -> Vec<String>;
    fn set_watch_rule_enabled(&self, id: &str, enabled: bool) -> Result<bool, String>;
    fn delete_watch_rule(&self, id: &str) -> Result<bool, String>;
    fn save_watch_rule(&self, rule: &WatchRule) -> Result<(), String>;
    fn fantasy_roster_keys(&self, league_name: Option<&str>) -> Option<FantasyRosterKeys>;
}
