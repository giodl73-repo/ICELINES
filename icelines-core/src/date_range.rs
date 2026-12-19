//! Compatibility imports for date-window scoring.

pub use icelines_domain_kit::game_scoring::GameScoring;
pub use icelines_query_contract::date_range_report::{
    parse_sort_chain, scoring_rows, select_scoring_rows, valid_scoring_sort, ScoringFilter,
    ScoringRow, SortTerm, SCORING_COLUMNS,
};
