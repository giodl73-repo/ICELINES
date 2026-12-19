//! Default landing decoder for direct library callers.

use super::{
    acquire_official_identity_candidates_with_decoder, IdentityReviewWorkboardView,
    OfficialIdentityAcquisitionOptions, OfficialIdentityCandidateBoardView, Result,
};
use icelines_sources::nhl::official_identity_landing::parse_official_identity_landing;

/// Acquire official identity candidates with the canonical landing decoder.
pub async fn acquire_official_identity_candidates(
    workboard: &IdentityReviewWorkboardView,
    options: OfficialIdentityAcquisitionOptions,
) -> Result<OfficialIdentityCandidateBoardView> {
    acquire_official_identity_candidates_with_decoder(
        parse_official_identity_landing,
        workboard,
        options,
    )
    .await
}
