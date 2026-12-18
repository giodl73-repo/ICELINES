//! Provider-neutral fragments used by fetch-owned source-package assembly.

use crate::ahl::roster_stats::AhlRosterStatsOutput;
use crate::nhl::club_publication::ClubPublicationOutput;
use crate::nhl::contract_publication::ContractPublicationOutput;
use crate::nhl::draft_picks::DraftPicksOutput;
use crate::nhl::termination_publication::TerminationPublicationOutput;
use crate::nhl::trade_tracker::TradeTrackerOutput;
pub use icelines_source_contract::fragment::SourcePackageFragment;
use icelines_source_contract::source_facts::SourceExclusion;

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

impl From<&DraftPicksOutput> for SourcePackageFragment {
    fn from(output: &DraftPicksOutput) -> Self {
        Self {
            identity_proposals: output.identity_proposals.clone(),
            staged_player_assertions: output.staged_assertions.clone(),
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

impl From<&TradeTrackerOutput> for SourcePackageFragment {
    fn from(output: &TradeTrackerOutput) -> Self {
        let source_id = output.evidence.source_id().clone();
        let exclusions = output
            .ignored_assets
            .iter()
            .enumerate()
            .map(|(index, asset)| SourceExclusion {
                exclusion_id: format!(
                    "trade-asset:{}:{}:{}:{:03}",
                    asset.transaction_row,
                    asset.from.as_str(),
                    asset.to.as_str(),
                    index + 1
                ),
                stage: "source_normalization".to_owned(),
                subject: None,
                reason_code: "non_player_trade_asset".to_owned(),
                message: asset.description.clone(),
                source_ids: vec![source_id.clone()],
            })
            .collect();
        Self {
            identity_proposals: output.identity_proposals.clone(),
            staged_player_assertions: output.staged_assertions.clone(),
            exclusions,
            ..Self::default()
        }
    }
}
