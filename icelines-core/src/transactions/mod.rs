//! Transaction search, trade grouping, and compatibility exports.

pub mod grouping;
pub mod search;

pub use icelines_domain_kit::transactions::{classifier, sanitize};
pub use icelines_source_contract::transactions::{Transaction, TransactionKind, TRANSACTIONS_EARLIEST_SEASON};

pub use classifier::{classify, other_rate, CURRENT_CLASSIFIER_VERSION};
pub use grouping::trade_group_id;
pub use sanitize::sanitize as sanitize_description;
pub use search::{description_matches_query, transactions_for_player};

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
