//! Provider-neutral fragments for source-package assembly.

use crate::source_facts::{
    FactAssertion, ProviderIdentityProposal, SourceExclusion, SourceFact, StagedPlayerAssertion,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourcePackageFragment {
    pub fact_assertions: Vec<FactAssertion<SourceFact>>,
    pub identity_proposals: Vec<ProviderIdentityProposal>,
    pub staged_player_assertions: Vec<StagedPlayerAssertion>,
    pub exclusions: Vec<SourceExclusion>,
}

impl SourcePackageFragment {
    pub fn from_facts(fact_assertions: Vec<FactAssertion<SourceFact>>) -> Self {
        Self {
            fact_assertions,
            ..Self::default()
        }
    }

    pub fn combine(mut self, mut other: Self) -> Self {
        self.fact_assertions.append(&mut other.fact_assertions);
        self.identity_proposals
            .append(&mut other.identity_proposals);
        self.staged_player_assertions
            .append(&mut other.staged_player_assertions);
        self.exclusions.append(&mut other.exclusions);
        self
    }
}
