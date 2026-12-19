//! Provider-neutral fragments used by fetch-owned source-package assembly.

use crate::ahl::roster_stats::AhlRosterStatsOutput;
use crate::nhl::club_publication::ClubPublicationOutput;
use crate::nhl::contract_publication::ContractPublicationOutput;
use crate::nhl::termination_publication::TerminationPublicationOutput;
pub use icelines_source_contract::fragment::SourcePackageFragment;

impl From<&ClubPublicationOutput> for SourcePackageFragment {
    fn from(output: &ClubPublicationOutput) -> Self {
        Self {
            identity_proposals: output.identity_proposals.clone(),
            staged_player_assertions: output.staged_assertions.clone(),
            ..Self::default()
        }
    }
}

impl From<&ContractPublicationOutput> for SourcePackageFragment {
    fn from(output: &ContractPublicationOutput) -> Self {
        Self {
            identity_proposals: vec![output.identity_proposal.clone()],
            staged_player_assertions: vec![output.staged_assertion.clone()],
            ..Self::default()
        }
    }
}

impl From<&TerminationPublicationOutput> for SourcePackageFragment {
    fn from(output: &TerminationPublicationOutput) -> Self {
        Self {
            identity_proposals: vec![output.identity_proposal.clone()],
            staged_player_assertions: vec![output.staged_assertion.clone()],
            ..Self::default()
        }
    }
}

impl From<&AhlRosterStatsOutput> for SourcePackageFragment {
    fn from(output: &AhlRosterStatsOutput) -> Self {
        Self {
            identity_proposals: output.identity_proposals.clone(),
            staged_player_assertions: output.staged_assertions.clone(),
            ..Self::default()
        }
    }
}
