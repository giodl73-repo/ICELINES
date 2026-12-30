//! Finalized identity-review ledger document and validated output records.

use chrono::{DateTime, Utc};
use icelines_domain_kit::season::Season;
use serde::{Deserialize, Serialize};

use crate::source_facts::{IdentityReviewAction, IdentityReviewDecision, ProviderId, SourceUrl};

pub const IDENTITY_REVIEW_LEDGER_V1: &str = "identity_review_ledger.v1";

#[derive(Debug, Clone, PartialEq)]
pub struct IdentityReviewLedgerOutput {
    pub season: Season,
    pub reviewed_at: DateTime<Utc>,
    pub registry_url: SourceUrl,
    pub provider: ProviderId,
    pub decisions: Vec<IdentityReviewDecision>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityReviewLedgerDocument {
    pub schema: String,
    pub season: u32,
    pub provider: String,
    pub registry_url: String,
    pub reviewer: String,
    pub reviewed_at: String,
    pub decisions: Vec<IdentityReviewLedgerRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityReviewLedgerRow {
    pub decision_id: String,
    pub proposal_id: String,
    pub action: IdentityReviewAction,
    pub player_id: Option<u32>,
    pub rationale: String,
    pub evidence: Vec<IdentityReviewEvidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityReviewEvidence {
    pub source_id: String,
    pub source_url: String,
    pub provider: String,
    pub captured_at: String,
    pub content_sha256: String,
    pub adapter_version: String,
}
