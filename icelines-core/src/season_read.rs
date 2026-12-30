//! Borrowed season-stat access independent of repository storage layout.
//!
//! This additive interface does not replace `SeasonStats`, `PlayerView::stats`,
//! repository ownership, or serialization. Implementors return coherent references
//! for one player/season/type and preserve every optional payload's missingness.

/// Read-only access to one coherent season row, without requiring `&SeasonStats`.
///
/// References borrow their owner; callers cannot retain them across mutation.
/// Implementors may resolve separately stored typed payloads lazily. No conversion,
/// allocation, width narrowing or fabricated whole-row reference is required.
/// PlayerView retains its identity-based id semantics; valid repository views have
/// the same id in their identity and season row. Core computations are shared
/// with the existing PlayerView methods and the stat catalog.
///
/// ```compile_fail
/// use icelines_core::{fixtures, SeasonStatsRead};
/// let mut row = fixtures::stats(1, 20252026, "EDM").build();
/// let read: &dyn SeasonStatsRead = &row;
/// let totals = read.totals();
/// row.totals.points += 1;
/// std::hint::black_box(totals.points);
/// ```
pub use icelines_query_contract::season_read::SeasonStatsRead;
