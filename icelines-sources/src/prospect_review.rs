//! Canonical composition for reviewed prospect source ledgers.

use icelines_source_contract::prospect_review::{ProspectAuditAdapters, ProspectReviewAdapters};

use crate::ahl::roster_stats::AhlRosterStatsV1Adapter;
use crate::compat::ahl_identity_review_v1::AhlIdentityReviewV1Adapter;
use crate::prospect_live::canonical_prospect_live_adapters;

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

pub fn canonical_prospect_audit_adapters() -> ProspectAuditAdapters<'static> {
    ProspectAuditAdapters {
        live: canonical_prospect_live_adapters(),
        review: canonical_prospect_review_adapters(),
        ahl_roster: &AhlRosterStatsV1Adapter,
        ahl_review: |season, team, captured, url, roster| {
            Ok(Box::new(AhlIdentityReviewV1Adapter::new(
                season, team, captured, url, roster,
            )?))
        },
    }
}
