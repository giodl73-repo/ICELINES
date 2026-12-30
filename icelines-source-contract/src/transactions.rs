//! Transaction reader interface and compatibility exports.

pub use icelines_domain_kit::transactions::{
    Transaction, TransactionKind, TRANSACTIONS_EARLIEST_SEASON,
};

/// Reads the available transaction rows for a season.
pub trait TransactionProvider: Send + Sync {
    fn load_transactions(&self, season: &str) -> anyhow::Result<Vec<Transaction>>;
}
