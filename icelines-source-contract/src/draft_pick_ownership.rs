//! Reviewed draft-pick ownership records and row-level provenance.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeDraftPickOwnershipStatus {
    ConfirmedUnconditional,
    Conditional,
    Encumbered,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeDraftPickOwnershipInput {
    pub asset_id: String,
    pub owner: String,
    pub original_team: String,
    pub draft_year: u16,
    pub round: u8,
    pub status: TradeDraftPickOwnershipStatus,
    #[serde(default)]
    pub conditions: Option<String>,
    pub source_url: String,
    pub observed_at: String,
}
