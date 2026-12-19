//! Typed source adapters for reviewed prospect evidence ledgers.

use chrono::{DateTime, Utc};
use icelines_domain_kit::season::Season;
use std::collections::BTreeMap;

use crate::adapter::SourceAdapter;
use crate::identity_review::IdentityReviewLedgerOutput;
use crate::source_facts::{FactAssertion, OrganizationId, ProviderId, SourceFact, SourceUrl};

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
