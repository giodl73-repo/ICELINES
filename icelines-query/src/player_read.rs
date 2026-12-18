//! Borrowed player facts for query consumers.

/// ```compile_fail,E0506
/// use icelines_core::{fixtures, SeasonStatsRead};
/// use icelines_query::PlayerRead;
/// let identity = fixtures::identity(1).build();
/// let mut row = fixtures::stats(1, 20252026, "EDM").build();
/// let read = PlayerRead { identity: &identity, stats: &row, contract: None };
/// let totals = read.stats.totals();
/// row.totals.points += 1;
/// std::hint::black_box(totals.points);
/// ```
pub use icelines_query_contract::player_read::PlayerRead;
