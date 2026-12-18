//! Shared NHL schedule game records.

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScheduledGame {
    pub game_id: u64,
    pub date: String,
    pub game_type: u8,
    pub away_abbrev: String,
    pub away_name: String,
    pub home_abbrev: String,
    pub home_name: String,
    pub start_time_utc: String,
    pub away_score: Option<u8>,
    pub home_score: Option<u8>,
    pub game_state: Option<String>,
    pub last_period: Option<String>,
    pub series_game: Option<String>,
    pub away_wins: Option<u8>,
    pub home_wins: Option<u8>,
}

impl ScheduledGame {
    pub fn is_playoff(&self) -> bool {
        self.game_type == 3
    }

    pub fn is_final(&self) -> bool {
        matches!(self.game_state.as_deref(), Some("FINAL") | Some("OFF"))
    }

    pub fn is_live(&self) -> bool {
        matches!(self.game_state.as_deref(), Some("LIVE") | Some("CRIT"))
    }

    pub fn involves(&self, abbrev: &str) -> bool {
        self.away_abbrev == abbrev || self.home_abbrev == abbrev
    }

    pub fn series_label(&self) -> Option<String> {
        let gm = self.series_game.as_deref()?;
        let aw = self.away_wins?;
        let hw = self.home_wins?;
        Some(format!(
            "{} {aw}–{hw} {} · {gm}",
            self.away_abbrev, self.home_abbrev
        ))
    }
}
