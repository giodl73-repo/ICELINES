//! Compatibility exports for portable source normalization.
#![deny(unsafe_code)]

pub use icelines_core::source_normalization::{
    build_goalie_identity, build_goalie_season_stats, build_identity, build_skater_stats,
    NormalizationError,
};
