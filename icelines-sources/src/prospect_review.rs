//! Canonical composition for reviewed prospect source ledgers.

use icelines_source_contract::prospect_review::ProspectReviewAdapters;

use crate::identity_review::IdentityReviewLedgerV1Adapter;
use crate::nhl::camp_participation::CampParticipationLedgerV1Adapter;
use crate::nhl::contract_control::ContractControlLedgerV1Adapter;

pub fn canonical_prospect_review_adapters() -> ProspectReviewAdapters<'static> {
    ProspectReviewAdapters {
        contract_control: &ContractControlLedgerV1Adapter,
        camp_participation: &CampParticipationLedgerV1Adapter,
        identity_review: &IdentityReviewLedgerV1Adapter,
    }
}
