//! Staged official draft selections and identity evidence.

use chrono::{DateTime, Utc};

use crate::source_facts::{
    EffectiveTime, OrganizationId, ProposalId, ProviderIdentityProposal, StagedPlayerAssertion,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedDraftSelection {
    pub proposal_id: ProposalId,
    pub organization: OrganizationId,
    pub year: u16,
    pub round: u8,
    pub overall: u16,
    pub position_code: String,
    pub occurred_at: EffectiveTime,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForfeitedDraftSlot {
    pub organization: OrganizationId,
    pub round: u8,
    pub overall: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftPicksOutput {
    pub identity_proposals: Vec<ProviderIdentityProposal>,
    pub selections: Vec<StagedDraftSelection>,
    pub staged_assertions: Vec<StagedPlayerAssertion>,
    pub forfeited_slots: Vec<ForfeitedDraftSlot>,
}

/// Decode the captured official draft class for the given season and capture time.
pub type DraftClassDecoder = fn(u16, DateTime<Utc>, &[u8]) -> Result<DraftPicksOutput, String>;
