//! Default replay composition for direct library callers of the census API.

use super::{
    build_prospect_census_from_source_package_with_replay,
    select_controlled_prospect_studies_with_replay, ControlledProspectStudySelection,
    ProspectCensusPlayerPipelineEvidence, ProspectCensusView, ProspectDevelopmentStudyView,
    ProspectGoalieDevelopmentStudyView, SourcePackage,
};
use icelines_sources::current_state::CanonicalPlayerStateReplay;

/// Select studies using the canonical IceLines player-state policy.
pub fn select_controlled_prospect_studies(
    package: &SourcePackage,
    studies: Vec<ProspectDevelopmentStudyView>,
    goalie_studies: Vec<ProspectGoalieDevelopmentStudyView>,
) -> Result<ControlledProspectStudySelection, String> {
    select_controlled_prospect_studies_with_replay(
        &CanonicalPlayerStateReplay,
        package,
        studies,
        goalie_studies,
    )
}

/// Build a source-backed census using the canonical IceLines player-state policy.
pub fn build_prospect_census_from_source_package(
    package: &SourcePackage,
    pipeline: &[ProspectCensusPlayerPipelineEvidence],
    requested_ranking_depth: usize,
    eligibility_policy_version: &str,
) -> Result<ProspectCensusView, String> {
    build_prospect_census_from_source_package_with_replay(
        &CanonicalPlayerStateReplay,
        package,
        pipeline,
        requested_ranking_depth,
        eligibility_policy_version,
    )
}
