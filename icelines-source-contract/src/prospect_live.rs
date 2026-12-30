//! Official NHL live-source adapter selection for prospect audits.

use chrono::{DateTime, Utc};
use std::collections::BTreeMap;

use crate::adapter::SourceAdapter;
use crate::draft_picks::DraftPicksOutput;
use crate::source_facts::{
    EffectiveTime, FactAssertion, OrganizationId, ProposalId, ProviderIdentityProposal,
    SourceEvidence, SourceFact, StagedPlayerAssertion,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedRightsTransfer {
    pub proposal_id: ProposalId,
    pub from: OrganizationId,
    pub to: OrganizationId,
    pub occurred_at: EffectiveTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IgnoredTradeAsset {
    pub transaction_row: usize,
    pub from: OrganizationId,
    pub to: OrganizationId,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TradeTrackerOutput {
    pub evidence: SourceEvidence,
    pub identity_proposals: Vec<ProviderIdentityProposal>,
    pub transfers: Vec<StagedRightsTransfer>,
    pub staged_assertions: Vec<StagedPlayerAssertion>,
    pub ignored_assets: Vec<IgnoredTradeAsset>,
}

pub type AuditSourceAdapter<T> = Box<dyn SourceAdapter<Output = T> + Send + Sync>;
pub type AuditFact = FactAssertion<SourceFact>;
pub type DraftAuditAdapter =
    fn(u16, DateTime<Utc>) -> Result<AuditSourceAdapter<DraftPicksOutput>, String>;
pub type RosterAuditAdapter =
    fn(&str, DateTime<Utc>) -> Result<AuditSourceAdapter<Vec<AuditFact>>, String>;
pub type LandingAuditAdapter =
    fn(u32, DateTime<Utc>) -> Result<AuditSourceAdapter<Option<AuditFact>>, String>;
pub type TradeAuditAdapter = fn(
    i32,
    DateTime<Utc>,
    &str,
    BTreeMap<String, OrganizationId>,
) -> Result<AuditSourceAdapter<TradeTrackerOutput>, String>;

/// Factories selected by the binary and instantiated with verified capture context.
pub struct ProspectLiveAdapters {
    pub draft: DraftAuditAdapter,
    pub roster: RosterAuditAdapter,
    pub landing: LandingAuditAdapter,
    pub trade: TradeAuditAdapter,
}
