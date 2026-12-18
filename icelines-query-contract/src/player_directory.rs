//! Shared player-directory results and lookup operations.

/// Phase Lady Byng (LB.3) — one match candidate from a bundled-bio
/// name search. Carries enough context for a disambiguation prompt
/// when more than one match exists.
#[derive(Debug, Clone)]
pub struct PlayerCandidate {
    pub pid: u32,
    pub full_name: String,
    /// Most recent team abbreviation seen for this pid in the bundle
    /// scan. `None` if no team data was carried (rare; goalies' summary
    /// rows always have it).
    pub last_team: Option<String>,
    /// Most recent season YYYYZZZZ id this pid was seen in.
    pub last_season: Option<u32>,
    /// True if the candidate came from goalie-summary rows (vs skater
    /// bios). Both lookups run; this flag tells the caller whether
    /// to dispatch GoalieDetailById vs PlayerById when resolving.
    pub is_goalie: bool,
}

/// Looks up the player records available to the current runtime.
pub trait PlayerDirectory: Send + Sync {
    /// Returns name matches with enough context to disambiguate them.
    fn candidates(&self, name: &str) -> Vec<PlayerCandidate>;

    /// Returns the available record for this exact NHL player ID.
    fn candidate_by_id(&self, pid: u32) -> Option<PlayerCandidate>;

    /// Returns the first match using the adapter's legacy name search order.
    fn first_named_id(&self, name: &str) -> Option<u32>;
}
