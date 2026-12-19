//! Typed source adapters for reviewed prospect evidence ledgers.

use chrono::{DateTime, Utc};
use icelines_domain_kit::season::Season;
use std::collections::BTreeMap;

use crate::adapter::SourceAdapter;
use crate::identity_review::IdentityReviewLedgerOutput;
use crate::prospect_live::{AuditSourceAdapter, ProspectLiveAdapters};
use crate::source_facts::{
    ClubRef, FactAssertion, IdentityReviewDecision, OrganizationId, ProposalId, ProviderId,
    ProviderIdentityProposal, SourceFact, SourceUrl, StagedPlayerAssertion,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ContractControlLedgerOutput {
    pub season: Season,
    pub captured_at: DateTime<Utc>,
    pub coverage_source_url: SourceUrl,
    pub provider: ProviderId,
    pub records_by_organization: BTreeMap<OrganizationId, usize>,
    pub facts: Vec<FactAssertion<SourceFact>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CampParticipationLedgerOutput {
    pub season: Season,
    pub captured_at: DateTime<Utc>,
    pub coverage_source_url: SourceUrl,
    pub provider: ProviderId,
    pub records_by_organization: BTreeMap<OrganizationId, usize>,
    pub facts: Vec<FactAssertion<SourceFact>>,
}

/// Concrete ledger adapters selected by the application's composition root.
pub struct ProspectReviewAdapters<'a> {
    pub contract_control: &'a (dyn SourceAdapter<Output = ContractControlLedgerOutput> + Sync),
    pub camp_participation: &'a (dyn SourceAdapter<Output = CampParticipationLedgerOutput> + Sync),
    pub identity_review: &'a (dyn SourceAdapter<Output = IdentityReviewLedgerOutput> + Sync),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedAhlRosterObservation {
    pub proposal_id: ProposalId,
    pub provider_player_id: String,
    pub season: Season,
    pub ahl_club: ClubRef,
    pub nhl_affiliate: Option<OrganizationId>,
    pub observed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AhlRosterStatsOutput {
    pub identity_proposals: Vec<ProviderIdentityProposal>,
    pub roster_observations: Vec<StagedAhlRosterObservation>,
    pub staged_assertions: Vec<StagedPlayerAssertion>,
}

pub type AhlReviewAdapter = fn(
    u32,
    &str,
    DateTime<Utc>,
    &str,
    &AhlRosterStatsOutput,
) -> Result<AuditSourceAdapter<Vec<IdentityReviewDecision>>, String>;

/// All source adapters selected for an audit by the application.
pub struct ProspectAuditAdapters<'a> {
    pub live: ProspectLiveAdapters,
    pub review: ProspectReviewAdapters<'a>,
    pub ahl_roster: &'a (dyn SourceAdapter<Output = AhlRosterStatsOutput> + Sync),
    pub ahl_review: AhlReviewAdapter,
}
