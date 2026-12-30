//! Reads of published matchup cards by stable game identity.

pub trait MatchupCardReader<Card>: Send + Sync {
    /// Returns `None` when no publication exists for this key.
    fn read_matchup_card(
        &self,
        season: u32,
        game_id: u64,
        focus_team: &str,
    ) -> Result<Option<Card>, String>;
}
