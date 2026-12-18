//! Persisted transaction records shared by the source adapter and consumers.

use icelines_domain_kit::teams::TeamAbbr;
pub use icelines_domain_kit::transactions::TransactionKind;
use serde::{Deserialize, Serialize};

/// Persisted transaction shape, post-classification + sanitization.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Transaction {
    /// Calendar date YYYY-MM-DD. T.3 is responsible for converting raw
    /// ESPN timestamps (typically `2026-04-29T04:00:00Z`) into NHL
    /// operational TZ (America/New_York) before bucketing.
    pub date: String,

    /// Primary team in canonical NHL form (TBL not TB; SJS not SJ).
    /// `None` for league-wide rows; surfaced as the synthetic `LEAGUE`
    /// bucket in CLI / TUI filters.
    pub team: Option<TeamAbbr>,

    /// Classified kind. `Other` is a real outcome — never bail when a
    /// description doesn't match a known pattern.
    pub kind: TransactionKind,

    /// Sanitized prose. Control chars stripped, whitespace normalized.
    /// Kept verbatim otherwise so we can re-classify on a regex update
    /// without re-fetching from ESPN (see `CURRENT_CLASSIFIER_VERSION`).
    pub description: String,

    /// Stable hash over (date, team, description) for dedup / idempotency.
    pub id: String,

    /// Trade-mirror grouping. Set when this row appears to be one side of
    /// a multi-team move. UI collapses rows sharing a non-None group_id.
    /// See `grouping::trade_group_id`.
    #[serde(default)]
    pub trade_group_id: Option<String>,

    /// Classifier version that produced `kind`. On load, if this is less
    /// than `CURRENT_CLASSIFIER_VERSION`, re-run `classify()` against
    /// `description` so bundled snapshots don't fossilize stale classes.
    pub classifier_version: u16,
}

/// Reads the available transaction rows for a season.
pub trait TransactionProvider: Send + Sync {
    fn load_transactions(&self, season: &str) -> anyhow::Result<Vec<Transaction>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l0_transaction_serde_roundtrip() {
        let tx = Transaction {
            date: "2026-04-29".to_owned(),
            team: Some(TeamAbbr("TBL".to_owned())),
            kind: TransactionKind::Trade,
            description: "Acquired D X from NSH".to_owned(),
            id: "deadbeef".to_owned(),
            trade_group_id: Some("group1".to_owned()),
            classifier_version: 1,
        };
        let json = serde_json::to_string(&tx).unwrap();
        let back: Transaction = serde_json::from_str(&json).unwrap();
        assert_eq!(tx, back);
    }

    #[test]
    fn l0_transaction_team_none_serializes_cleanly() {
        let tx = Transaction {
            date: "2026-04-29".to_owned(),
            team: None,
            kind: TransactionKind::Other,
            description: "League-wide reassignment deadline".to_owned(),
            id: "abc".to_owned(),
            trade_group_id: None,
            classifier_version: 1,
        };
        let json = serde_json::to_string(&tx).unwrap();
        assert!(
            json.contains("\"team\":null"),
            "team=None must serialize as null, got: {json}"
        );
    }
}
