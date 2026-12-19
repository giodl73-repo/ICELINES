//! Default review adapters for the original source-audit entry points.

use super::{
    run_prospect_source_audit_with_source_adapters, NhlApiClient, ProspectSourceAuditArtifacts,
    ProspectSourceAuditError, ProspectSourceAuditInput, ProspectSourceCatalog, SourcePackage,
    SourcePackageStore,
};
use icelines_source_contract::prospect_live::ProspectLiveAdapters;
use icelines_source_contract::prospect_review::{ProspectAuditAdapters, ProspectReviewAdapters};
use icelines_sources::prospect_live::canonical_prospect_live_adapters;
use icelines_sources::prospect_review::{
    canonical_prospect_audit_adapters, canonical_prospect_review_adapters,
};

pub async fn run_prospect_source_audit(
    client: &NhlApiClient,
    store: &SourcePackageStore,
    catalog: &ProspectSourceCatalog,
    input: ProspectSourceAuditInput,
) -> Result<SourcePackage, ProspectSourceAuditError> {
    run_prospect_source_audit_with_artifacts(
        client,
        store,
        catalog,
        input,
        ProspectSourceAuditArtifacts::default(),
    )
    .await
}

pub async fn run_prospect_source_audit_with_artifacts(
    client: &NhlApiClient,
    store: &SourcePackageStore,
    catalog: &ProspectSourceCatalog,
    input: ProspectSourceAuditInput,
    artifacts: ProspectSourceAuditArtifacts,
) -> Result<SourcePackage, ProspectSourceAuditError> {
    run_prospect_source_audit_with_review_adapters(
        canonical_prospect_review_adapters(),
        client,
        store,
        catalog,
        input,
        artifacts,
    )
    .await
}

pub async fn run_prospect_source_audit_with_review_adapters(
    review_adapters: ProspectReviewAdapters<'_>,
    client: &NhlApiClient,
    store: &SourcePackageStore,
    catalog: &ProspectSourceCatalog,
    input: ProspectSourceAuditInput,
    artifacts: ProspectSourceAuditArtifacts,
) -> Result<SourcePackage, ProspectSourceAuditError> {
    run_prospect_source_audit_with_adapters(
        canonical_prospect_live_adapters(),
        review_adapters,
        client,
        store,
        catalog,
        input,
        artifacts,
    )
    .await
}

pub async fn run_prospect_source_audit_with_adapters(
    live: ProspectLiveAdapters,
    review: ProspectReviewAdapters<'_>,
    client: &NhlApiClient,
    store: &SourcePackageStore,
    catalog: &ProspectSourceCatalog,
    input: ProspectSourceAuditInput,
    artifacts: ProspectSourceAuditArtifacts,
) -> Result<SourcePackage, ProspectSourceAuditError> {
    let adapters = ProspectAuditAdapters {
        live,
        review,
        ..canonical_prospect_audit_adapters()
    };
    run_prospect_source_audit_with_source_adapters(
        adapters, client, store, catalog, input, artifacts,
    )
    .await
}
