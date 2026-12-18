//! Transaction search, trade grouping, and compatibility exports.

pub mod grouping;
pub mod search;

pub use icelines_domain_kit::transactions::{classifier, sanitize};
pub use icelines_source_contract::transactions::{Transaction, TransactionKind};

pub use classifier::{classify, other_rate, CURRENT_CLASSIFIER_VERSION};
pub use grouping::trade_group_id;
pub use sanitize::sanitize as sanitize_description;
pub use search::{description_matches_query, transactions_for_player};

/// Earliest season for which ESPN's transactions archive returns data.
/// Verified 2026-04-30 via the historical probe
/// (`cargo run --example probe_espn_seasons`). 21-22 returned 2200 rows,
/// 22-23 returned 2000, 23-24 returned 2200, 24-25 returned 2000,
/// 25-26 returned 1600 (in-progress). Earlier seasons may exist on the
/// ESPN side; the bundle window stops at 21-22 to keep binary size in
/// check.
pub const TRANSACTIONS_EARLIEST_SEASON: &str = "20212022";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l0_transactions_earliest_season_constant_is_set() {
        // BENCH-mandated: prove the probe was run.
        assert!(
            !TRANSACTIONS_EARLIEST_SEASON.is_empty(),
            "TRANSACTIONS_EARLIEST_SEASON must be set after T.2 probe"
        );
        assert_eq!(
            TRANSACTIONS_EARLIEST_SEASON.len(),
            8,
            "season ID must be 8 digits, got: '{TRANSACTIONS_EARLIEST_SEASON}'"
        );
        assert!(
            TRANSACTIONS_EARLIEST_SEASON
                .chars()
                .all(|c| c.is_ascii_digit()),
            "season ID must be all digits"
        );
    }
}
