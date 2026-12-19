//! Portable coverage audit and canonical balanced Window manifest.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use icelines_domain_kit::teams::CANONICAL_TEAMS;
use serde::Serialize;

use crate::organization_window::{
    OrganizationWindowError, OrganizationWindowManifestView, WindowCohortKind,
    WindowCohortManifest, WindowDimensionManifest, WindowHorizon, WindowMissingPolicy,
    WindowNormalizationMethod, WindowProfileWeight, WindowSignalFamilyCap,
    ORGANIZATION_WINDOW_CLASSIFICATION_METHOD, ORGANIZATION_WINDOW_MANIFEST_SCHEMA,
};

pub const TEAM_CATALOG_VERSION: &str = "nhl_32.v1";
pub const BALANCED_MANIFEST_CREATED_AT: &str = "2026-07-27";

pub const ORGANIZATION_WINDOW_BALANCED_MANIFEST_ID: &str = "balanced.v1";
pub const ORGANIZATION_WINDOW_SOURCE_COVERAGE_SCHEMA: &str =
    "organization_window_source_coverage.v1";
pub const ORGANIZATION_WINDOW_SOURCE_COVERAGE_JSON_SCHEMA: &str =
    include_str!("../../design/schemas/organization_window_source_coverage.v1.schema.json");

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct WindowSourceProfileCoverageView {
    pub profile_key: String,
    pub method_version: String,
    pub required: bool,
    pub organizations_with_observation: usize,
    pub organizations_with_value: usize,
    pub missing_organizations: Vec<String>,
    pub complete: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct OrganizationWindowSourceCoverageView {
    pub schema: String,
    pub season: u32,
    pub as_of: NaiveDate,
    pub package_fingerprint: String,
    pub board_fingerprint: String,
    pub expected_organizations: usize,
    pub profiles: Vec<WindowSourceProfileCoverageView>,
    pub complete_required_profiles: usize,
    pub required_profiles: usize,
    pub rank_eligible_organizations: usize,
    #[serde(default)]
    pub carry_forward_observations: usize,
    pub production_ranked: bool,
    pub disclosures: Vec<String>,
}

/// Validate a persisted source-coverage audit before another lifecycle
/// document relies on it. The audit is intentionally derived evidence rather
/// than an authority of its own, so validation checks every declared count and
/// profile against the canonical `balanced.v1` manifest.
pub fn validate_organization_window_source_coverage(
    coverage: &OrganizationWindowSourceCoverageView,
) -> Result<(), OrganizationWindowError> {
    if coverage.schema != ORGANIZATION_WINDOW_SOURCE_COVERAGE_SCHEMA {
        return Err(OrganizationWindowError::UnsupportedSchema {
            contract: "organization Window source coverage",
            found: coverage.schema.clone(),
        });
    }
    let expected_organizations = CANONICAL_TEAMS
        .iter()
        .map(|(team, _)| (*team).to_owned())
        .collect::<BTreeSet<_>>();
    if coverage.expected_organizations != expected_organizations.len()
        || coverage.package_fingerprint.trim().is_empty()
        || coverage.board_fingerprint.trim().is_empty()
        || coverage.rank_eligible_organizations > expected_organizations.len()
        || coverage.disclosures.is_empty()
        || coverage
            .disclosures
            .iter()
            .any(|disclosure| disclosure.trim().is_empty())
    {
        return Err(OrganizationWindowError::InvalidBoard(
            "source coverage has invalid cohort, fingerprints, rank count, or disclosures"
                .to_owned(),
        ));
    }

    let manifest = balanced_organization_window_manifest(BALANCED_MANIFEST_CREATED_AT);
    let expected_profiles = manifest
        .dimensions
        .iter()
        .flat_map(|dimension| &dimension.profiles)
        .map(|profile| {
            (
                (profile.profile_key.clone(), profile.method_version.clone()),
                profile.required,
            )
        })
        .collect::<BTreeMap<_, _>>();
    if coverage.profiles.len() != expected_profiles.len() {
        return Err(OrganizationWindowError::InvalidBoard(format!(
            "source coverage declares {} profiles but balanced.v1 requires {}",
            coverage.profiles.len(),
            expected_profiles.len()
        )));
    }

    let mut seen = BTreeSet::new();
    let mut complete_required_profiles = 0usize;
    for profile in &coverage.profiles {
        let id = (profile.profile_key.clone(), profile.method_version.clone());
        let Some(expected_required) = expected_profiles.get(&id).copied() else {
            return Err(OrganizationWindowError::UnknownProfileMethod(format!(
                "{}@{}",
                profile.profile_key, profile.method_version
            )));
        };
        if !seen.insert(id)
            || profile.required != expected_required
            || profile.organizations_with_observation > expected_organizations.len()
            || profile.organizations_with_value > profile.organizations_with_observation
        {
            return Err(OrganizationWindowError::InvalidBoard(format!(
                "source coverage row {}@{} has duplicate identity, invalid requirement, or impossible counts",
                profile.profile_key, profile.method_version
            )));
        }
        let missing = profile
            .missing_organizations
            .iter()
            .cloned()
            .collect::<BTreeSet<_>>();
        if missing.len() != profile.missing_organizations.len()
            || !missing.is_subset(&expected_organizations)
            || missing.len() + profile.organizations_with_value != expected_organizations.len()
            || profile.complete != missing.is_empty()
        {
            return Err(OrganizationWindowError::InvalidBoard(format!(
                "source coverage row {}@{} has inconsistent missing-team evidence",
                profile.profile_key, profile.method_version
            )));
        }
        if profile.required && profile.complete {
            complete_required_profiles += 1;
        }
    }

    let required_profiles = expected_profiles
        .values()
        .filter(|required| **required)
        .count();
    let expected_production_ranked = coverage.rank_eligible_organizations
        == expected_organizations.len()
        && coverage.carry_forward_observations == 0
        && complete_required_profiles == required_profiles;
    if coverage.required_profiles != required_profiles
        || coverage.complete_required_profiles != complete_required_profiles
        || coverage.production_ranked != expected_production_ranked
    {
        return Err(OrganizationWindowError::InvalidBoard(
            "source coverage summary does not match its canonical profile rows".to_owned(),
        ));
    }
    Ok(())
}

pub fn balanced_organization_window_manifest(
    created_at: impl Into<String>,
) -> OrganizationWindowManifestView {
    let teams = CANONICAL_TEAMS
        .iter()
        .map(|(abbreviation, _)| (*abbreviation).to_owned())
        .collect();
    OrganizationWindowManifestView {
        schema: ORGANIZATION_WINDOW_MANIFEST_SCHEMA.to_owned(),
        manifest_id: ORGANIZATION_WINDOW_BALANCED_MANIFEST_ID.to_owned(),
        label: "Balanced organization Window".to_owned(),
        description: "A descriptive, evidence-aware balance of current NHL strength, deployment, pipeline, development, and resilience.".to_owned(),
        manifest_version: "1.0.0".to_owned(),
        comparison_cohort: WindowCohortManifest {
            kind: WindowCohortKind::CurrentNhl,
            team_catalog_version: TEAM_CATALOG_VERSION.to_owned(),
            expected_organizations: teams,
        },
        normalization_method: WindowNormalizationMethod::EmpiricalPercentile,
        primary_horizon: WindowHorizon::Current,
        dimensions: vec![
            dimension(
                "nhl_strength",
                "NHL strength",
                0.35,
                0.75,
                vec![
                    profile("nhl.team_strength", "icecast_team_strength.v1", 0.20, true),
                    profile("nhl.expected_points", "icecast_expected_points.v1", 0.20, true),
                    profile("nhl.forward_depth", "lineup_forward_depth.v1", 0.20, true),
                    profile("nhl.defense_depth", "lineup_defense_depth.v1", 0.20, true),
                    profile("nhl.goalie_quality", "lineup_goalie_quality.v1", 0.20, true),
                ],
                vec![cap("lineup_depth", 0.40)],
            ),
            dimension(
                "deployment",
                "Deployment",
                0.15,
                0.60,
                vec![
                    profile("deployment.power_play_depth", "lineup_power_play_depth.v1", 0.50, true),
                    profile("deployment.penalty_kill_depth", "lineup_penalty_kill_depth.v1", 0.50, true),
                ],
                vec![cap("special_teams", 1.0)],
            ),
            dimension(
                "pipeline",
                "Pipeline",
                0.20,
                0.65,
                vec![
                    profile("pipeline.prospect_pool", "prospect_pool_score.v1", 0.30, true),
                    profile("pipeline.prospect_development", "prospect_development_score.v1", 0.25, true),
                    profile("pipeline.prospect_readiness", "prospect_readiness_score.v1", 0.25, true),
                    profile("pipeline.training_camp_arrival", "training_camp_arrival.v1", 0.20, true),
                ],
                vec![cap("prospect_program", 0.80)],
            ),
            dimension(
                "development_system",
                "Development system",
                0.15,
                0.60,
                vec![
                    profile("development.organization_depth", "organization_lineup_depth.v1", 0.40, true),
                    profile("development.recall_depth", "organization_recall_depth.v1", 0.30, true),
                    profile("development.prospect_conversion", "prospect_conversion_efficiency.v1", 0.30, false),
                ],
                vec![cap("organization_depth", 0.70)],
            ),
            dimension(
                "resilience",
                "Resilience",
                0.15,
                0.60,
                vec![
                    profile("resilience.goalie_dependency", "lineup_goalie_dependency.v1", 0.30, true),
                    profile("resilience.schedule_fatigue", "schedule_fatigue_exposure.v1", 0.30, true),
                    profile("resilience.roster_concentration", "lineup_value_concentration.v1", 0.40, true),
                ],
                vec![cap("lineup_depth", 0.40)],
            ),
        ],
        missing_policy: WindowMissingPolicy::WithholdRank,
        classification_method: ORGANIZATION_WINDOW_CLASSIFICATION_METHOD.to_owned(),
        created_at: created_at.into(),
        fingerprint: String::new(),
    }
}

fn profile(key: &str, method: &str, weight: f64, required: bool) -> WindowProfileWeight {
    WindowProfileWeight {
        profile_key: key.to_owned(),
        method_version: method.to_owned(),
        weight,
        required,
    }
}

fn cap(family: &str, maximum_weight: f64) -> WindowSignalFamilyCap {
    WindowSignalFamilyCap {
        signal_family: family.to_owned(),
        maximum_weight,
    }
}

fn dimension(
    key: &str,
    label: &str,
    weight: f64,
    minimum_coverage: f64,
    profiles: Vec<WindowProfileWeight>,
    signal_family_caps: Vec<WindowSignalFamilyCap>,
) -> WindowDimensionManifest {
    WindowDimensionManifest {
        key: key.to_owned(),
        label: label.to_owned(),
        weight,
        minimum_coverage,
        rank_required: true,
        profiles,
        signal_family_caps,
    }
}
