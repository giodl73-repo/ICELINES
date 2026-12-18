//! Time source for reproducible query evaluation.

use chrono::{DateTime, Utc};

/// Time source. Production injects `SystemClock`; tests inject
/// `MockClock` so staleness math is deterministic. Foster.4's sync
/// engine takes `&dyn Clock`.
pub trait Clock: Send + Sync {
    fn now(&self) -> DateTime<Utc>;
}
