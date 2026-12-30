//! League-wide preseason affiliate facts workboard.
//!
//! This is a composition/readiness artifact, not an assignment model. It
//! merges the rollover candidate pool with professional-game evidence and
//! names every authority still required before an AHL projection can exist.

use std::collections::{BTreeMap, BTreeSet};

use chrono::DateTime;
use icelines_domain_kit::{
    ahl_affiliate::{
        build_ahl_affiliate_projection, AhlAffiliatePlayerInput, AhlAffiliateProjectionInput,
        AhlDevelopmentRuleInput, AhlRosterPoolAuthority, AhlRosterPoolAuthorityKind,
    },
    teams::Position,
};
use icelines_query_contract::organization_profile_history::{
    seal_organization_profile_history, OrganizationProfileHistoryView,
    ORGANIZATION_PROFILE_HISTORY_SCHEMA,
};
use icelines_query_contract::organization_window::{
    OrganizationProfileInput, WindowEvidenceView, WindowFreshness, WindowHorizon, WindowProfileStatus,
};
use icelines_query_contract::organization_window_adapters::{
    seal_organization_window_source_package, OrganizationWindowSourcePackageView,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    ahl::AhlFeedError,
    ahl_professional_games::{AhlProfessionalGameLedgerView, AHL_PROFESSIONAL_GAME_LEDGER_SCHEMA},
    ahl_rollover::{
        AhlPreseasonDecisionKind, AhlPreseasonLeagueRolloverView, AhlPreseasonPositionGroup,
        AhlPreseasonRolloverOrigin, AHL_PRESEASON_LEAGUE_ROLLOVER_SCHEMA,
    },
};

pub const AHL_PRESEASON_LEAGUE_FACTS_WORKBOARD_SCHEMA: &str =
    "ahl_preseason_league_facts_workboard.v1";
pub const AHL_PRESEASON_LEAGUE_FACTS_OVERLAY_SCHEMA: &str = "ahl_preseason_league_facts_overlay.v1";
pub const AHL_PRESEASON_LEAGUE_FACTS_APPLICATION_SCHEMA: &str =
    "ahl_preseason_league_facts_application.v1";
pub const AHL_PRESEASON_LEAGUE_PROJECTION_INPUTS_SCHEMA: &str =
    "ahl_preseason_league_projection_inputs.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AhlPreseasonFactBlocker {
    IdentityReview,
    OrganizationStatus,
    WaiverClearance,
    ExactPosition,
    ProjectedScore,
    ProspectStatus,
    RecallReadiness,
    ProfessionalGames,
    DevelopmentRuleQualification,
    AssignmentAuthority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AhlPreseasonFactsCandidateStatus {
    Candidate,
    NotAssigned,
    ProjectedNhlRoster,
    Departed,
    OtherLeague,
    IdentityBlocked,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AhlPreseasonAssignmentAuthority {
    pub method: String,
    pub as_of: String,
    pub source_fingerprint: String,
    pub source_url: String,
    pub provider_player_id: String,
    pub evidence_state: String,
    pub evidence_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AhlPreseasonWaiverAuthority {
    pub result: String,
    pub waiver_date: String,
    pub cutoff: String,
    pub source_fingerprint: String,
    pub source_urls: Vec<String>,
    pub reviewer: String,
    pub reviewed_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AhlPreseasonFactsPlayerRow {
    pub nhl_player_id: Option<u32>,
    pub display_name: String,
    pub status: AhlPreseasonFactsCandidateStatus,
    pub origins: Vec<AhlPreseasonRolloverOrigin>,
    pub position_group: AhlPreseasonPositionGroup,
    pub primary_position: Option<Position>,
    pub eligible_positions: Vec<Position>,
    pub projected_score: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projected_score_method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projected_score_confidence: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projected_score_sample_games: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projected_score_source_fingerprint: Option<String>,
    #[serde(default)]
    pub prospect: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prospect_method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prospect_source_fingerprint: Option<String>,
    #[serde(default)]
    pub recall_readiness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recall_readiness_method: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recall_readiness_confidence: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recall_readiness_coverage: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recall_readiness_source_fingerprint: Option<String>,
    #[serde(default)]
    pub assigned_to_affiliate: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assignment_authority: Option<AhlPreseasonAssignmentAuthority>,
    #[serde(default)]
    pub waiver_cleared: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiver_authority: Option<AhlPreseasonWaiverAuthority>,
    #[serde(default)]
    pub review_source_urls: Vec<String>,
    #[serde(default)]
    pub review_note: Option<String>,
    #[serde(default)]
    pub reviewer: Option<String>,
    #[serde(default)]
    pub reviewed_at: Option<String>,
    pub professional_games_at_season_start: Option<u32>,
    pub development_rule_qualified: Option<bool>,
    pub blockers: Vec<AhlPreseasonFactBlocker>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AhlPreseasonFactsTeamCounts {
    pub players: usize,
    pub candidates: usize,
    pub facts_ready_candidates: usize,
    #[serde(default)]
    pub not_assigned: usize,
    pub projected_nhl_roster: usize,
    pub explicit_departures: usize,
    pub identity_blocked: usize,
    pub missing_assignment_authority: usize,
    pub missing_organization_status: usize,
    pub missing_waiver_clearance: usize,
    pub missing_exact_position: usize,
    pub missing_projected_score: usize,
    pub missing_prospect_status: usize,
    pub missing_recall_readiness: usize,
    pub missing_professional_games: usize,
    pub missing_development_rule_qualification: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AhlPreseasonFactsTeamView {
    pub nhl_team: String,
    pub ahl_team: String,
    #[serde(default)]
    pub source_urls: Vec<String>,
    pub counts: AhlPreseasonFactsTeamCounts,
    pub players: Vec<AhlPreseasonFactsPlayerRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AhlPreseasonLeagueFactsWorkboardView {
    pub schema: String,
    pub prior_season: u32,
    pub target_season: u32,
    pub professional_game_policy_id: String,
    pub professional_game_policy_authority: String,
    #[serde(default)]
    pub professional_game_threshold: u32,
    #[serde(default)]
    pub source_fingerprint: String,
    pub teams: usize,
    pub candidates: usize,
    pub facts_ready_candidates: usize,
    pub blocker_counts: BTreeMap<AhlPreseasonFactBlocker, usize>,
    pub team_workboards: Vec<AhlPreseasonFactsTeamView>,
    pub disclosures: Vec<String>,
}

/// Separately reviewed facts. Every optional field clears only its matching
/// blocker; absence is never interpreted as false or zero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AhlPreseasonPlayerFactsOverlayRow {
    pub nhl_team: String,
    pub nhl_player_id: u32,
    #[serde(default)]
    pub primary_position: Option<Position>,
    #[serde(default)]
    pub eligible_positions: Option<Vec<Position>>,
    #[serde(default)]
    pub projected_score: Option<f64>,
    #[serde(default)]
    pub prospect: Option<bool>,
    #[serde(default)]
    pub recall_readiness: Option<f64>,
    #[serde(default)]
    pub assigned_to_affiliate: Option<bool>,
    #[serde(default)]
    pub waiver_cleared: Option<bool>,
    pub source_urls: Vec<String>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AhlPreseasonLeagueFactsOverlay {
    pub schema: String,
    pub prior_season: u32,
    pub target_season: u32,
    pub workboard_fingerprint: String,
    pub draft: bool,
    #[serde(default)]
    pub reviewer: Option<String>,
    #[serde(default)]
    pub reviewed_at: Option<String>,
    pub rows: Vec<AhlPreseasonPlayerFactsOverlayRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AhlPreseasonLeagueFactsApplicationView {
    pub schema: String,
    pub source_workboard_fingerprint: String,
    pub overlay_fingerprint: String,
    pub prior_season: u32,
    pub target_season: u32,
    pub rows_applied: usize,
    pub candidates: usize,
    pub facts_ready_candidates: usize,
    pub blocker_counts: BTreeMap<AhlPreseasonFactBlocker, usize>,
    pub workboard: AhlPreseasonLeagueFactsWorkboardView,
    pub disclosures: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AhlPreseasonLeagueProjectionInputFailure {
    pub nhl_team: String,
    pub ahl_team: String,
    pub reason: String,
    pub blocker_counts: BTreeMap<AhlPreseasonFactBlocker, usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AhlPreseasonLeagueProjectionInputsView {
    pub schema: String,
    pub target_season: u32,
    pub facts_application_fingerprint: String,
    pub teams_requested: usize,
    pub teams_built: usize,
    pub inputs: Vec<AhlAffiliateProjectionInput>,
    pub failures: Vec<AhlPreseasonLeagueProjectionInputFailure>,
    pub disclosures: Vec<String>,
}

pub fn build_ahl_preseason_league_facts_workboard(
    rollover: &AhlPreseasonLeagueRolloverView,
    professional_games: &AhlProfessionalGameLedgerView,
) -> Result<AhlPreseasonLeagueFactsWorkboardView, AhlFeedError> {
    if rollover.schema != AHL_PRESEASON_LEAGUE_ROLLOVER_SCHEMA
        || professional_games.schema != AHL_PROFESSIONAL_GAME_LEDGER_SCHEMA
        || rollover.prior_season != professional_games.prior_season
        || rollover.target_season != professional_games.target_season
        || rollover.teams_built != rollover.rollovers.len()
        || rollover.teams_requested != rollover.teams_built + rollover.failures.len()
        || !rollover.failures.is_empty()
    {
        return Err(AhlFeedError::Validation(
            "preseason facts workboard requires complete matching league rollover and professional-game authorities"
                .to_owned(),
        ));
    }
    let ledger = professional_games
        .players
        .iter()
        .map(|player| (player.nhl_player_id, player))
        .collect::<BTreeMap<_, _>>();
    if ledger.len() != professional_games.players.len() {
        return Err(AhlFeedError::Validation(
            "professional-game ledger contains duplicate players".to_owned(),
        ));
    }
    let mut team_names = BTreeSet::new();
    let mut team_workboards = Vec::with_capacity(rollover.rollovers.len());
    let mut blocker_counts = BTreeMap::new();
    for team in &rollover.rollovers {
        if !team_names.insert(team.nhl_team.as_str())
            || team.prior_season != rollover.prior_season
            || team.target_season != rollover.target_season
        {
            return Err(AhlFeedError::Validation(
                "preseason facts rollover contains duplicate or mismatched teams".to_owned(),
            ));
        }
        let mut players = Vec::with_capacity(team.players.len());
        for player in &team.players {
            let status = if !player.identity_reviewed {
                AhlPreseasonFactsCandidateStatus::IdentityBlocked
            } else if player.modal_nhl_roster {
                AhlPreseasonFactsCandidateStatus::ProjectedNhlRoster
            } else {
                match player.organization_decision {
                    Some(AhlPreseasonDecisionKind::Departed) => {
                        AhlPreseasonFactsCandidateStatus::Departed
                    }
                    Some(AhlPreseasonDecisionKind::OtherLeague) => {
                        AhlPreseasonFactsCandidateStatus::OtherLeague
                    }
                    _ => AhlPreseasonFactsCandidateStatus::Candidate,
                }
            };
            let evidence = player.nhl_player_id.and_then(|id| ledger.get(&id).copied());
            let primary_position = player
                .primary_position
                .or_else(|| evidence.and_then(|row| row.official_position));
            let eligible_positions = if player.eligible_positions.is_empty() {
                primary_position.into_iter().collect()
            } else {
                player.eligible_positions.clone()
            };
            let position_group = if player.position_group == AhlPreseasonPositionGroup::Unknown {
                primary_position.map_or(AhlPreseasonPositionGroup::Unknown, |position| {
                    if position == Position::Goalie {
                        AhlPreseasonPositionGroup::Goalie
                    } else if position == Position::Defense {
                        AhlPreseasonPositionGroup::Defense
                    } else {
                        AhlPreseasonPositionGroup::Forward
                    }
                })
            } else {
                player.position_group
            };
            let professional_games_at_season_start =
                evidence.and_then(|row| row.professional_games_at_season_start);
            let development_rule_qualified =
                evidence.and_then(|row| row.development_rule_qualified);
            let mut blockers = BTreeSet::new();
            if status == AhlPreseasonFactsCandidateStatus::IdentityBlocked {
                blockers.insert(AhlPreseasonFactBlocker::IdentityReview);
            }
            if status == AhlPreseasonFactsCandidateStatus::Candidate {
                blockers.insert(AhlPreseasonFactBlocker::AssignmentAuthority);
                blockers.insert(AhlPreseasonFactBlocker::ProspectStatus);
                blockers.insert(AhlPreseasonFactBlocker::RecallReadiness);
                if player
                    .blockers
                    .iter()
                    .any(|blocker| blocker == "organization_status_review")
                {
                    blockers.insert(AhlPreseasonFactBlocker::OrganizationStatus);
                }
                if player
                    .blockers
                    .iter()
                    .any(|blocker| blocker == "waiver_clearance")
                {
                    blockers.insert(AhlPreseasonFactBlocker::WaiverClearance);
                }
                if primary_position.is_none()
                    || !primary_position
                        .is_some_and(|position| eligible_positions.contains(&position))
                {
                    blockers.insert(AhlPreseasonFactBlocker::ExactPosition);
                }
                if player.projected_score.is_none() {
                    blockers.insert(AhlPreseasonFactBlocker::ProjectedScore);
                }
                if position_group != AhlPreseasonPositionGroup::Goalie {
                    if professional_games_at_season_start.is_none() {
                        blockers.insert(AhlPreseasonFactBlocker::ProfessionalGames);
                    }
                    if development_rule_qualified.is_none() {
                        blockers.insert(AhlPreseasonFactBlocker::DevelopmentRuleQualification);
                    }
                }
            }
            let blockers = blockers.into_iter().collect::<Vec<_>>();
            for blocker in &blockers {
                *blocker_counts.entry(*blocker).or_default() += 1;
            }
            players.push(AhlPreseasonFactsPlayerRow {
                nhl_player_id: player.nhl_player_id,
                display_name: player.display_name.clone(),
                status,
                origins: player.origins.clone(),
                position_group,
                primary_position,
                eligible_positions,
                projected_score: player.projected_score,
                projected_score_method: None,
                projected_score_confidence: None,
                projected_score_sample_games: None,
                projected_score_source_fingerprint: None,
                prospect: None,
                prospect_method: None,
                prospect_source_fingerprint: None,
                recall_readiness: None,
                recall_readiness_method: None,
                recall_readiness_confidence: None,
                recall_readiness_coverage: None,
                recall_readiness_source_fingerprint: None,
                assigned_to_affiliate: None,
                assignment_authority: None,
                waiver_cleared: player.waiver_exempt.filter(|waiver_exempt| *waiver_exempt),
                waiver_authority: None,
                review_source_urls: Vec::new(),
                review_note: None,
                reviewer: None,
                reviewed_at: None,
                professional_games_at_season_start,
                development_rule_qualified,
                blockers,
            });
        }
        players.sort_by(|left, right| {
            left.status
                .ordinal()
                .cmp(&right.status.ordinal())
                .then_with(|| left.position_group.cmp(&right.position_group))
                .then_with(|| left.display_name.cmp(&right.display_name))
        });
        let counts = team_counts(&players);
        team_workboards.push(AhlPreseasonFactsTeamView {
            nhl_team: team.nhl_team.clone(),
            ahl_team: team.ahl_team.clone(),
            source_urls: team.source_urls.clone(),
            counts,
            players,
        });
    }
    team_workboards.sort_by(|left, right| left.nhl_team.cmp(&right.nhl_team));
    let candidates = team_workboards
        .iter()
        .map(|team| team.counts.candidates)
        .sum();
    let facts_ready_candidates = team_workboards
        .iter()
        .map(|team| team.counts.facts_ready_candidates)
        .sum();
    let mut view = AhlPreseasonLeagueFactsWorkboardView {
        schema: AHL_PRESEASON_LEAGUE_FACTS_WORKBOARD_SCHEMA.to_owned(),
        prior_season: rollover.prior_season,
        target_season: rollover.target_season,
        professional_game_policy_id: professional_games.policy_id.clone(),
        professional_game_policy_authority: format!(
            "{:?}",
            professional_games.policy_authority_status
        )
        .to_ascii_lowercase(),
        professional_game_threshold: professional_games.threshold,
        source_fingerprint: String::new(),
        teams: team_workboards.len(),
        candidates,
        facts_ready_candidates,
        blocker_counts,
        team_workboards,
        disclosures: vec![
            "This workboard composes evidence gaps; it does not assign any player to an affiliate.".to_owned(),
            "Every viable preseason candidate requires explicit assignment, prospect-status, and recall-readiness authority. Waiver exposure is not clearance.".to_owned(),
            "Skater development-rule qualification remains blocked until the professional-game policy is final; goaltenders are outside the dressed-skater development rule.".to_owned(),
        ],
    };
    view.source_fingerprint = fingerprint_workboard(&view)?;
    Ok(view)
}

pub fn apply_ahl_preseason_league_facts_overlay(
    workboard: &AhlPreseasonLeagueFactsWorkboardView,
    overlay: &AhlPreseasonLeagueFactsOverlay,
) -> Result<AhlPreseasonLeagueFactsApplicationView, AhlFeedError> {
    validate_workboard(workboard)?;
    validate_overlay(workboard, overlay)?;
    let overlay_fingerprint = fingerprint_overlay(overlay)?;
    let source_workboard_fingerprint = workboard.source_fingerprint.clone();
    let mut applied = workboard.clone();
    let locations = applied
        .team_workboards
        .iter()
        .enumerate()
        .flat_map(|(team_index, team)| {
            team.players
                .iter()
                .enumerate()
                .filter_map(move |(player_index, player)| {
                    player.nhl_player_id.map(|player_id| {
                        (
                            (team.nhl_team.clone(), player_id),
                            (team_index, player_index),
                        )
                    })
                })
        })
        .collect::<BTreeMap<_, _>>();
    for fact in &overlay.rows {
        let (team_index, player_index) = locations
            .get(&(fact.nhl_team.clone(), fact.nhl_player_id))
            .copied()
            .ok_or_else(|| {
                AhlFeedError::Validation(format!(
                    "preseason facts overlay references unknown player {} for {}",
                    fact.nhl_player_id, fact.nhl_team
                ))
            })?;
        let player = &mut applied.team_workboards[team_index].players[player_index];
        if player.status != AhlPreseasonFactsCandidateStatus::Candidate {
            return Err(AhlFeedError::Validation(format!(
                "preseason facts overlay can only review active candidates; {} for {} is {:?}",
                fact.nhl_player_id, fact.nhl_team, player.status
            )));
        }
        apply_player_fact(
            player,
            fact,
            overlay.reviewer.as_deref().unwrap_or_default(),
            overlay.reviewed_at.as_deref().unwrap_or_default(),
        )?;
    }
    recompute_workboard(&mut applied)?;
    applied.disclosures.push(format!(
        "Reviewed facts overlay {} applied by {} at {}; fields absent from the overlay remain blocked.",
        overlay_fingerprint,
        overlay.reviewer.as_deref().unwrap_or_default(),
        overlay.reviewed_at.as_deref().unwrap_or_default()
    ));
    applied.source_fingerprint = fingerprint_workboard(&applied)?;
    Ok(AhlPreseasonLeagueFactsApplicationView {
        schema: AHL_PRESEASON_LEAGUE_FACTS_APPLICATION_SCHEMA.to_owned(),
        source_workboard_fingerprint,
        overlay_fingerprint,
        prior_season: applied.prior_season,
        target_season: applied.target_season,
        rows_applied: overlay.rows.len(),
        candidates: applied.candidates,
        facts_ready_candidates: applied.facts_ready_candidates,
        blocker_counts: applied.blocker_counts.clone(),
        workboard: applied,
        disclosures: vec![
            "Application clears only explicitly reviewed facts and never creates an AHL assignment from a camp outcome.".to_owned(),
            "A reviewed not-assigned decision removes that player from the candidate pool; it is not rewritten as another-league or departed status.".to_owned(),
        ],
    })
}

pub fn build_ahl_preseason_league_facts_overlay_draft(
    workboard: &AhlPreseasonLeagueFactsWorkboardView,
) -> Result<AhlPreseasonLeagueFactsOverlay, AhlFeedError> {
    validate_workboard(workboard)?;
    let rows = workboard
        .team_workboards
        .iter()
        .flat_map(|team| {
            team.players.iter().filter_map(|player| {
                (player.status == AhlPreseasonFactsCandidateStatus::Candidate)
                    .then_some(player.nhl_player_id)
                    .flatten()
                    .map(|nhl_player_id| AhlPreseasonPlayerFactsOverlayRow {
                        nhl_team: team.nhl_team.clone(),
                        nhl_player_id,
                        primary_position: None,
                        eligible_positions: None,
                        projected_score: None,
                        prospect: None,
                        recall_readiness: None,
                        assigned_to_affiliate: None,
                        waiver_cleared: None,
                        source_urls: Vec::new(),
                        note: String::new(),
                    })
            })
        })
        .collect();
    Ok(AhlPreseasonLeagueFactsOverlay {
        schema: AHL_PRESEASON_LEAGUE_FACTS_OVERLAY_SCHEMA.to_owned(),
        prior_season: workboard.prior_season,
        target_season: workboard.target_season,
        workboard_fingerprint: workboard.source_fingerprint.clone(),
        draft: true,
        reviewer: None,
        reviewed_at: None,
        rows,
    })
}

pub fn build_ahl_preseason_league_projection_inputs(
    application: &AhlPreseasonLeagueFactsApplicationView,
    rule: &AhlDevelopmentRuleInput,
) -> Result<AhlPreseasonLeagueProjectionInputsView, AhlFeedError> {
    validate_facts_application(application)?;
    if application.workboard.professional_game_policy_authority != "final"
        || rule.professional_game_threshold != application.workboard.professional_game_threshold
        || rule.dressed_skaters != 18
        || rule.minimum_development_skaters > rule.dressed_skaters
        || reqwest::Url::parse(&rule.source_url)
            .ok()
            .is_none_or(|url| !matches!(url.scheme(), "http" | "https"))
        || DateTime::parse_from_rfc3339(&rule.checked_at).is_err()
    {
        return Err(AhlFeedError::Validation(
            "preseason projection lowering requires matching final professional-game and valid AHL dressed-roster rule authority"
                .to_owned(),
        ));
    }
    let facts_application_fingerprint = fingerprint_application(application)?;
    let mut inputs = Vec::new();
    let mut failures = Vec::new();
    for team in &application.workboard.team_workboards {
        let mut blocker_counts = BTreeMap::new();
        for player in &team.players {
            for blocker in &player.blockers {
                *blocker_counts.entry(*blocker).or_default() += 1;
            }
        }
        if team
            .players
            .iter()
            .any(|player| player.status == AhlPreseasonFactsCandidateStatus::IdentityBlocked)
            || !blocker_counts.is_empty()
        {
            failures.push(AhlPreseasonLeagueProjectionInputFailure {
                nhl_team: team.nhl_team.clone(),
                ahl_team: team.ahl_team.clone(),
                reason: "team retains identity or player-facts blockers".to_owned(),
                blocker_counts,
            });
            continue;
        }
        let mut source_urls = team.source_urls.iter().cloned().collect::<BTreeSet<_>>();
        source_urls.insert(rule.source_url.clone());
        let mut reviewed_at = Vec::new();
        let mut players = Vec::new();
        for player in team.players.iter().filter(|player| {
            player.status == AhlPreseasonFactsCandidateStatus::Candidate
                && player.assigned_to_affiliate == Some(true)
        }) {
            source_urls.extend(player.review_source_urls.iter().cloned());
            reviewed_at.extend(player.reviewed_at.iter().cloned());
            let (Some(player_id), Some(primary_position), Some(projected_score), Some(prospect)) = (
                player.nhl_player_id,
                player.primary_position,
                player.projected_score,
                player.prospect,
            ) else {
                return Err(AhlFeedError::Validation(format!(
                    "facts-ready player {} has incomplete lowering fields",
                    player.display_name
                )));
            };
            players.push(AhlAffiliatePlayerInput {
                player_id,
                display_name: player.display_name.clone(),
                primary_position,
                eligible_positions: player.eligible_positions.clone(),
                projected_score,
                prospect,
                recall_readiness: player.recall_readiness,
                professional_games_at_season_start: player.professional_games_at_season_start,
                development_rule_qualified: player.development_rule_qualified,
                assigned_to_affiliate: true,
                waiver_required: false,
                source_league: "AHL preseason projection".to_owned(),
            });
        }
        players.sort_by(|left, right| {
            left.player_id
                .cmp(&right.player_id)
                .then_with(|| left.display_name.cmp(&right.display_name))
        });
        reviewed_at.sort();
        let input = AhlAffiliateProjectionInput {
            nhl_team: team.nhl_team.clone(),
            ahl_team: team.ahl_team.clone(),
            season: application.target_season,
            rule: rule.clone(),
            pool_authority: AhlRosterPoolAuthority {
                kind: AhlRosterPoolAuthorityKind::PreseasonProjection,
                as_of: reviewed_at.last().cloned(),
                source_urls: source_urls.into_iter().collect(),
                note: Some(format!(
                    "Lowered from facts application {} and result workboard {}",
                    facts_application_fingerprint, application.workboard.source_fingerprint
                )),
            },
            players,
        };
        match build_ahl_affiliate_projection(&input) {
            Ok(_) => inputs.push(input),
            Err(reason) => failures.push(AhlPreseasonLeagueProjectionInputFailure {
                nhl_team: team.nhl_team.clone(),
                ahl_team: team.ahl_team.clone(),
                reason,
                blocker_counts: BTreeMap::new(),
            }),
        }
    }
    inputs.sort_by(|left, right| left.nhl_team.cmp(&right.nhl_team));
    failures.sort_by(|left, right| left.nhl_team.cmp(&right.nhl_team));
    Ok(AhlPreseasonLeagueProjectionInputsView {
        schema: AHL_PRESEASON_LEAGUE_PROJECTION_INPUTS_SCHEMA.to_owned(),
        target_season: application.target_season,
        facts_application_fingerprint,
        teams_requested: application.workboard.teams,
        teams_built: inputs.len(),
        inputs,
        failures,
        disclosures: vec![
            "Only fully reviewed assigned rows lower into preseason affiliate inputs; omitted or blocked candidates remain named team failures.".to_owned(),
            "Every emitted input has already passed the canonical 12F/6D/2G and AHL development-rule projection builder.".to_owned(),
        ],
    })
}

/// Build the two AHL-dependent standing Window observations from the completed
/// prior-season affiliate roster/stat evidence already present in a preseason
/// workboard. Current-season assignment blockers are intentionally irrelevant:
/// a prior-affiliate appearance is itself the historical organization fact.
pub fn build_prior_season_organization_profile_history(
    source_package: &OrganizationWindowSourcePackageView,
    workboard: &AhlPreseasonLeagueFactsWorkboardView,
    history_id: impl Into<String>,
    created_at: impl Into<String>,
) -> Result<OrganizationProfileHistoryView, AhlFeedError> {
    validate_workboard(workboard)?;
    let package = seal_organization_window_source_package(source_package.clone())
        .map_err(|error| AhlFeedError::Validation(error.to_string()))?;
    if package.season != workboard.prior_season
        || package.team_lineups.len() != workboard.teams
        || workboard.teams != 32
    {
        return Err(AhlFeedError::Validation(
            "profile-history baseline requires a matching 32-team prior-season Window package"
                .to_owned(),
        ));
    }
    let rule = AhlDevelopmentRuleInput {
        dressed_skaters: 18,
        minimum_development_skaters: 12,
        professional_game_threshold: workboard.professional_game_threshold,
        source_url: "https://theahl.com/faq".to_owned(),
        checked_at: package.as_of.to_string(),
    };
    let lineups = package
        .team_lineups
        .iter()
        .map(|lineup| (lineup.team.as_str(), lineup))
        .collect::<BTreeMap<_, _>>();
    let mut affiliates = Vec::new();
    for team in &workboard.team_workboards {
        let lineup = lineups.get(team.nhl_team.as_str()).ok_or_else(|| {
            AhlFeedError::Validation(format!(
                "prior-season package is missing the {} NHL lineup",
                team.nhl_team
            ))
        })?;
        let nhl_ids = lineup
            .forward_lines
            .iter()
            .flat_map(|line| [&line.left_wing, &line.center, &line.right_wing])
            .chain(
                lineup
                    .defense_pairs
                    .iter()
                    .flat_map(|pair| [&pair.left, &pair.right]),
            )
            .chain([&lineup.goalies.starter, &lineup.goalies.backup])
            .filter_map(|player| player.as_ref().map(|player| player.player_id))
            .collect::<BTreeSet<_>>();
        let mut seen = BTreeSet::new();
        let players = team
            .players
            .iter()
            .filter(|player| {
                player
                    .origins
                    .contains(&AhlPreseasonRolloverOrigin::PriorAffiliate)
            })
            .filter_map(|player| {
                let player_id = player.nhl_player_id?;
                let primary_position = player.primary_position?;
                let projected_score = player.projected_score?;
                let prospect = player.prospect?;
                if nhl_ids.contains(&player_id) || !seen.insert(player_id) {
                    return None;
                }
                Some(AhlAffiliatePlayerInput {
                    player_id,
                    display_name: player.display_name.clone(),
                    primary_position,
                    eligible_positions: player.eligible_positions.clone(),
                    projected_score,
                    prospect,
                    recall_readiness: player.recall_readiness,
                    professional_games_at_season_start: player.professional_games_at_season_start,
                    development_rule_qualified: player.development_rule_qualified,
                    assigned_to_affiliate: true,
                    waiver_required: false,
                    source_league: format!("observed {} AHL affiliate", workboard.prior_season),
                })
            })
            .collect::<Vec<_>>();
        let projection = build_ahl_affiliate_projection(&AhlAffiliateProjectionInput {
            nhl_team: team.nhl_team.clone(),
            ahl_team: team.ahl_team.clone(),
            season: workboard.prior_season,
            rule: rule.clone(),
            pool_authority: AhlRosterPoolAuthority {
                kind: AhlRosterPoolAuthorityKind::OfficialSnapshot,
                as_of: Some(package.as_of.to_string()),
                source_urls: team.source_urls.clone(),
                note: Some(
                    "Completed-season affiliate appearances lowered as an observed historical pool"
                        .to_owned(),
                ),
            },
            players,
        })
        .map_err(|reason| {
            AhlFeedError::Validation(format!(
                "build {} prior-season affiliate baseline: {reason}",
                team.nhl_team
            ))
        })?;
        affiliates.push(projection);
    }
    affiliates.sort_by(|left, right| left.nhl_team.cmp(&right.nhl_team));
    let workboards = workboard
        .team_workboards
        .iter()
        .map(|team| (team.nhl_team.as_str(), team))
        .collect::<BTreeMap<_, _>>();
    let mut observations = Vec::with_capacity(64);
    for affiliate in &affiliates {
        let lineup = lineups[affiliate.nhl_team.as_str()];
        let team_workboard = workboards[affiliate.nhl_team.as_str()];
        let facts = team_workboard
            .players
            .iter()
            .filter_map(|row| row.nhl_player_id.map(|player_id| (player_id, row)))
            .collect::<BTreeMap<_, _>>();
        let source_url = team_workboard.source_urls.first().cloned();
        let evidence = vec![
            WindowEvidenceView {
                source_schema: package.schema.clone(),
                source_id: package.fingerprint.clone(),
                captured_at: None,
                as_of: Some(package.as_of),
                freshness: WindowFreshness::Current,
                source_url: None,
            },
            WindowEvidenceView {
                source_schema: workboard.schema.clone(),
                source_id: workboard.source_fingerprint.clone(),
                captured_at: None,
                as_of: Some(package.as_of),
                freshness: WindowFreshness::Current,
                source_url,
            },
        ];

        let mut unit_values = Vec::new();
        let mut score_confidences = Vec::new();
        for line in &lineup.forward_lines {
            let players = [&line.left_wing, &line.center, &line.right_wing]
                .into_iter()
                .filter_map(|player| player.as_ref())
                .filter_map(|player| player.score.value.map(|value| (value, &player.score)))
                .collect::<Vec<_>>();
            if !players.is_empty() {
                unit_values.push(
                    players.iter().map(|(value, _)| value).sum::<f64>() / players.len() as f64,
                );
                score_confidences
                    .extend(players.iter().map(|(_, score)| score.coverage_pct / 100.0));
            }
        }
        for pair in &lineup.defense_pairs {
            let players = [&pair.left, &pair.right]
                .into_iter()
                .filter_map(|player| player.as_ref())
                .filter_map(|player| player.score.value.map(|value| (value, &player.score)))
                .collect::<Vec<_>>();
            if !players.is_empty() {
                unit_values.push(
                    players.iter().map(|(value, _)| value).sum::<f64>() / players.len() as f64,
                );
                score_confidences
                    .extend(players.iter().map(|(_, score)| score.coverage_pct / 100.0));
            }
        }
        let goalies = [&lineup.goalies.starter, &lineup.goalies.backup]
            .into_iter()
            .filter_map(|player| player.as_ref())
            .filter_map(|player| player.score.value.map(|value| (value, &player.score)))
            .collect::<Vec<_>>();
        if !goalies.is_empty() {
            unit_values
                .push(goalies.iter().map(|(value, _)| value).sum::<f64>() / goalies.len() as f64);
            score_confidences.extend(goalies.iter().map(|(_, score)| score.coverage_pct / 100.0));
        }
        let affiliate_scores = affiliate
            .players
            .iter()
            .map(|player| (player.player_id, player.projected_score))
            .collect::<BTreeMap<_, _>>();
        for unit in &affiliate.lines {
            let values = unit
                .player_ids
                .iter()
                .filter_map(|player_id| affiliate_scores.get(player_id).copied())
                .collect::<Vec<_>>();
            if !values.is_empty() {
                unit_values.push(values.iter().sum::<f64>() / values.len() as f64);
                score_confidences.extend(unit.player_ids.iter().filter_map(|player_id| {
                    facts
                        .get(player_id)
                        .and_then(|row| row.projected_score_confidence)
                }));
            }
        }
        let unit_coverage = (unit_values.len() as f64 / 16.0).min(1.0);
        let score_confidence =
            mean_values(&score_confidences).unwrap_or(unit_coverage) * unit_coverage;
        observations.push(OrganizationProfileInput {
            profile_key: "development.organization_depth".to_owned(),
            method_version: "organization_lineup_depth.v1".to_owned(),
            organization: affiliate.nhl_team.clone(),
            organization_identity_version: package.organization_identity_version.clone(),
            season: package.season,
            season_type: package.season_type.clone(),
            as_of: package.as_of,
            horizon: WindowHorizon::Current,
            raw_value: mean_values(&unit_values),
            raw_unit: "average_unit_score".to_owned(),
            sample_size: unit_values.len() as u64,
            confidence: score_confidence.clamp(0.0, 1.0),
            coverage: unit_coverage,
            status: WindowProfileStatus::Modeled,
            evidence: evidence.clone(),
            limitations: vec![
                "Completed-season NHL snapshots may contain partial units; missing units reduce coverage instead of being imputed.".to_owned(),
                "AHL line arrangement is modeled from observed affiliate participants under the documented development rule.".to_owned(),
            ],
            source_fingerprints: vec![package.fingerprint.clone(), workboard.source_fingerprint.clone()],
        });

        let mut recall_groups = [Vec::new(), Vec::new(), Vec::new()];
        for player in affiliate
            .players
            .iter()
            .filter(|player| player.assigned_to_affiliate)
        {
            let Some(readiness) = player.recall_readiness else {
                continue;
            };
            let group = match player.primary_position {
                Position::Center | Position::LeftWing | Position::RightWing => 0,
                Position::Defense => 1,
                Position::Goalie => 2,
            };
            let confidence = facts
                .get(&player.player_id)
                .and_then(|row| row.recall_readiness_confidence)
                .unwrap_or(0.0);
            recall_groups[group].push((readiness, confidence));
        }
        let recall_coverage = recall_groups
            .iter()
            .filter(|group| !group.is_empty())
            .count() as f64
            / 3.0;
        let mut recall_values = Vec::new();
        let mut recall_confidences = Vec::new();
        for group in &mut recall_groups {
            group.sort_by(|left, right| right.0.total_cmp(&left.0));
            for (readiness, confidence) in group.iter().take(2) {
                recall_values.push(*readiness);
                recall_confidences.push(*confidence);
            }
        }
        let recall_confidence =
            mean_values(&recall_confidences).unwrap_or(recall_coverage) * recall_coverage;
        observations.push(OrganizationProfileInput {
            profile_key: "development.recall_depth".to_owned(),
            method_version: "organization_recall_depth.v1".to_owned(),
            organization: affiliate.nhl_team.clone(),
            organization_identity_version: package.organization_identity_version.clone(),
            season: package.season,
            season_type: package.season_type.clone(),
            as_of: package.as_of,
            horizon: WindowHorizon::Current,
            raw_value: mean_values(&recall_values),
            raw_unit: "recall_score".to_owned(),
            sample_size: recall_values.len() as u64,
            confidence: recall_confidence.clamp(0.0, 1.0),
            coverage: recall_coverage,
            status: WindowProfileStatus::Modeled,
            evidence,
            limitations: vec![
                "Recall depth uses the top two completed-season affiliate candidates in each position group; missing groups reduce coverage.".to_owned(),
            ],
            source_fingerprints: vec![package.fingerprint.clone(), workboard.source_fingerprint.clone()],
        });
    }
    if observations.len() != 64 {
        return Err(AhlFeedError::Validation(format!(
            "profile-history baseline produced {} of 64 required AHL observations",
            observations.len()
        )));
    }
    seal_organization_profile_history(OrganizationProfileHistoryView {
        schema: ORGANIZATION_PROFILE_HISTORY_SCHEMA.to_owned(),
        history_id: history_id.into(),
        created_at: created_at.into(),
        organization_identity_version: package.organization_identity_version,
        observations,
        source_fingerprints: vec![
            format!("organization-window-source-package:{}", package.fingerprint),
            format!("ahl-preseason-workboard:{}", workboard.source_fingerprint),
        ],
        disclosures: vec![
            "The baseline combines completed-season NHL lineup scoring with observed prior-affiliate appearances; AHL line arrangement remains modeled under the documented development rule.".to_owned(),
            "Players dressed in the NHL snapshot are excluded from the affiliate pool; observed AHL participants are represented once in affiliate units.".to_owned(),
            "Target-season assignment, waiver, and organization-status blockers are excluded because they do not alter completed prior-season appearances.".to_owned(),
        ],
        fingerprint: String::new(),
    })
    .map_err(|error| AhlFeedError::Validation(error.to_string()))
}

fn mean_values(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

fn validate_facts_application(
    application: &AhlPreseasonLeagueFactsApplicationView,
) -> Result<(), AhlFeedError> {
    validate_workboard(&application.workboard)?;
    if application.schema != AHL_PRESEASON_LEAGUE_FACTS_APPLICATION_SCHEMA
        || application.source_workboard_fingerprint.trim().is_empty()
        || application.overlay_fingerprint.trim().is_empty()
        || application.prior_season != application.workboard.prior_season
        || application.target_season != application.workboard.target_season
        || application.candidates != application.workboard.candidates
        || application.facts_ready_candidates != application.workboard.facts_ready_candidates
        || application.blocker_counts != application.workboard.blocker_counts
    {
        return Err(AhlFeedError::Validation(
            "preseason facts application is incomplete or inconsistent with its result workboard"
                .to_owned(),
        ));
    }
    Ok(())
}

fn fingerprint_application(
    application: &AhlPreseasonLeagueFactsApplicationView,
) -> Result<String, AhlFeedError> {
    let bytes = serde_json::to_vec(application).map_err(|error| {
        AhlFeedError::Validation(format!("serialize preseason facts application: {error}"))
    })?;
    Ok(format!("sha256:{:x}", Sha256::digest(bytes)))
}

pub fn validate_workboard(
    workboard: &AhlPreseasonLeagueFactsWorkboardView,
) -> Result<(), AhlFeedError> {
    if workboard.schema != AHL_PRESEASON_LEAGUE_FACTS_WORKBOARD_SCHEMA
        || workboard.teams != workboard.team_workboards.len()
        || workboard.source_fingerprint.trim().is_empty()
        || workboard.source_fingerprint != fingerprint_workboard(workboard)?
    {
        return Err(AhlFeedError::Validation(
            "preseason facts workboard is mismatched, incomplete, or fingerprint-invalid"
                .to_owned(),
        ));
    }
    let mut teams = BTreeSet::new();
    let mut players = BTreeSet::new();
    if workboard.team_workboards.iter().any(|team| {
        team.nhl_team.trim().is_empty()
            || !teams.insert(team.nhl_team.as_str())
            || team.players.iter().any(|player| {
                let readiness_provenance_present = player.recall_readiness_method.is_some()
                    || player.recall_readiness_confidence.is_some()
                    || player.recall_readiness_coverage.is_some()
                    || player.recall_readiness_source_fingerprint.is_some();
                player
                    .nhl_player_id
                    .is_some_and(|id| !players.insert((team.nhl_team.as_str(), id)))
                    || player
                        .recall_readiness
                        .is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
                    || player
                        .recall_readiness_confidence
                        .is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
                    || player
                        .recall_readiness_coverage
                        .is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
                    || readiness_provenance_present
                        && (player.recall_readiness.is_none()
                            || player
                                .recall_readiness_method
                                .as_deref()
                                .is_none_or(str::is_empty)
                            || player.recall_readiness_confidence.is_none()
                            || player.recall_readiness_coverage.is_none()
                            || player
                                .recall_readiness_source_fingerprint
                                .as_deref()
                                .is_none_or(str::is_empty))
            })
    }) {
        return Err(AhlFeedError::Validation(
            "preseason facts workboard contains empty or duplicate team/player identities"
                .to_owned(),
        ));
    }
    Ok(())
}

fn validate_overlay(
    workboard: &AhlPreseasonLeagueFactsWorkboardView,
    overlay: &AhlPreseasonLeagueFactsOverlay,
) -> Result<(), AhlFeedError> {
    let reviewed_at_valid = overlay
        .reviewed_at
        .as_deref()
        .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
        .is_some();
    if overlay.schema != AHL_PRESEASON_LEAGUE_FACTS_OVERLAY_SCHEMA
        || overlay.prior_season != workboard.prior_season
        || overlay.target_season != workboard.target_season
        || overlay.workboard_fingerprint != workboard.source_fingerprint
        || overlay.draft
        || overlay
            .reviewer
            .as_deref()
            .is_none_or(|reviewer| reviewer.trim().is_empty())
        || !reviewed_at_valid
        || overlay.rows.is_empty()
    {
        return Err(AhlFeedError::Validation(
            "preseason facts overlay must be finalized and bound to the exact workboard".to_owned(),
        ));
    }
    let mut identities = BTreeSet::new();
    if overlay.rows.iter().any(|row| {
        row.nhl_team.trim().is_empty()
            || row.nhl_player_id == 0
            || row.note.trim().is_empty()
            || row.source_urls.is_empty()
            || row.source_urls.iter().any(|source| {
                reqwest::Url::parse(source)
                    .ok()
                    .is_none_or(|url| !matches!(url.scheme(), "http" | "https"))
            })
            || !identities.insert((row.nhl_team.as_str(), row.nhl_player_id))
            || row.projected_score.is_some_and(|score| !score.is_finite())
            || row.recall_readiness.is_some_and(|readiness| {
                !readiness.is_finite() || !(0.0..=1.0).contains(&readiness)
            })
            || row.eligible_positions.as_ref().is_some_and(|positions| {
                positions.is_empty()
                    || positions
                        .iter()
                        .enumerate()
                        .any(|(index, position)| positions[index + 1..].contains(position))
            })
            || matches!(row.waiver_cleared, Some(false))
                && matches!(row.assigned_to_affiliate, Some(true))
    }) {
        return Err(AhlFeedError::Validation(
            "preseason facts overlay contains invalid, duplicate, contradictory, or unsourced rows"
                .to_owned(),
        ));
    }
    Ok(())
}

fn apply_player_fact(
    player: &mut AhlPreseasonFactsPlayerRow,
    fact: &AhlPreseasonPlayerFactsOverlayRow,
    reviewer: &str,
    reviewed_at: &str,
) -> Result<(), AhlFeedError> {
    player.review_source_urls = fact.source_urls.clone();
    player.review_note = Some(fact.note.clone());
    player.reviewer = Some(reviewer.to_owned());
    player.reviewed_at = Some(reviewed_at.to_owned());
    merge_exact(
        &mut player.primary_position,
        fact.primary_position,
        "primary position",
    )?;
    if let Some(positions) = &fact.eligible_positions {
        if !player.eligible_positions.is_empty() && player.eligible_positions != *positions {
            return Err(AhlFeedError::Validation(format!(
                "preseason facts overlay conflicts with eligible positions for {}",
                player.display_name
            )));
        }
        player.eligible_positions = positions.clone();
    }
    if player.primary_position.is_some_and(|position| {
        !player.eligible_positions.is_empty() && !player.eligible_positions.contains(&position)
    }) {
        return Err(AhlFeedError::Validation(format!(
            "preseason facts overlay omits primary eligibility for {}",
            player.display_name
        )));
    }
    if let Some(score) = fact.projected_score {
        if player
            .projected_score
            .is_some_and(|current| (current - score).abs() > 1e-9)
        {
            return Err(AhlFeedError::Validation(format!(
                "preseason facts overlay conflicts with projected score for {}",
                player.display_name
            )));
        }
        player.projected_score = Some(score);
    }
    merge_exact(&mut player.prospect, fact.prospect, "prospect status")?;
    merge_exact(
        &mut player.recall_readiness,
        fact.recall_readiness,
        "recall readiness",
    )?;
    merge_exact(
        &mut player.assigned_to_affiliate,
        fact.assigned_to_affiliate,
        "assignment",
    )?;
    merge_exact(
        &mut player.waiver_cleared,
        fact.waiver_cleared,
        "waiver clearance",
    )?;
    if player.assigned_to_affiliate == Some(false) {
        player.status = AhlPreseasonFactsCandidateStatus::NotAssigned;
        player.blockers.clear();
        return Ok(());
    }
    let has_exact_position = player
        .primary_position
        .is_some_and(|position| player.eligible_positions.contains(&position));
    let has_projected_score = player.projected_score.is_some();
    let has_prospect_status = player.prospect.is_some();
    let has_recall_readiness = player.recall_readiness.is_some();
    let has_assignment = player.assigned_to_affiliate.is_some();
    let has_waiver_clearance = player.waiver_cleared == Some(true);
    clear_if(
        &mut player.blockers,
        AhlPreseasonFactBlocker::ExactPosition,
        has_exact_position,
    );
    clear_if(
        &mut player.blockers,
        AhlPreseasonFactBlocker::ProjectedScore,
        has_projected_score,
    );
    clear_if(
        &mut player.blockers,
        AhlPreseasonFactBlocker::ProspectStatus,
        has_prospect_status,
    );
    clear_if(
        &mut player.blockers,
        AhlPreseasonFactBlocker::RecallReadiness,
        has_recall_readiness,
    );
    clear_if(
        &mut player.blockers,
        AhlPreseasonFactBlocker::AssignmentAuthority,
        has_assignment,
    );
    clear_if(
        &mut player.blockers,
        AhlPreseasonFactBlocker::WaiverClearance,
        has_waiver_clearance,
    );
    Ok(())
}

fn merge_exact<T: Copy + PartialEq>(
    current: &mut Option<T>,
    supplied: Option<T>,
    label: &str,
) -> Result<(), AhlFeedError> {
    if let Some(supplied) = supplied {
        if current.is_some_and(|current| current != supplied) {
            return Err(AhlFeedError::Validation(format!(
                "preseason facts overlay conflicts with existing {label}"
            )));
        }
        *current = Some(supplied);
    }
    Ok(())
}

fn clear_if(
    blockers: &mut Vec<AhlPreseasonFactBlocker>,
    blocker: AhlPreseasonFactBlocker,
    predicate: bool,
) {
    if predicate {
        blockers.retain(|candidate| *candidate != blocker);
    }
}

pub(crate) fn recompute_workboard(
    workboard: &mut AhlPreseasonLeagueFactsWorkboardView,
) -> Result<(), AhlFeedError> {
    let mut blocker_counts = BTreeMap::new();
    for team in &mut workboard.team_workboards {
        for player in &team.players {
            for blocker in &player.blockers {
                *blocker_counts.entry(*blocker).or_default() += 1;
            }
        }
        team.counts = team_counts(&team.players);
    }
    workboard.candidates = workboard
        .team_workboards
        .iter()
        .map(|team| team.counts.candidates)
        .sum();
    workboard.facts_ready_candidates = workboard
        .team_workboards
        .iter()
        .map(|team| team.counts.facts_ready_candidates)
        .sum();
    workboard.blocker_counts = blocker_counts;
    workboard.source_fingerprint.clear();
    Ok(())
}

pub(crate) fn fingerprint_workboard(
    workboard: &AhlPreseasonLeagueFactsWorkboardView,
) -> Result<String, AhlFeedError> {
    let mut canonical = workboard.clone();
    canonical.source_fingerprint.clear();
    canonical
        .team_workboards
        .sort_by(|left, right| left.nhl_team.cmp(&right.nhl_team));
    for team in &mut canonical.team_workboards {
        team.players.sort_by(|left, right| {
            left.nhl_player_id
                .cmp(&right.nhl_player_id)
                .then_with(|| left.display_name.cmp(&right.display_name))
        });
    }
    let bytes = serde_json::to_vec(&canonical).map_err(|error| {
        AhlFeedError::Validation(format!("serialize preseason facts workboard: {error}"))
    })?;
    Ok(format!("sha256:{:x}", Sha256::digest(bytes)))
}

fn fingerprint_overlay(overlay: &AhlPreseasonLeagueFactsOverlay) -> Result<String, AhlFeedError> {
    let mut canonical = overlay.clone();
    canonical.rows.sort_by(|left, right| {
        left.nhl_team
            .cmp(&right.nhl_team)
            .then_with(|| left.nhl_player_id.cmp(&right.nhl_player_id))
    });
    for row in &mut canonical.rows {
        row.source_urls.sort();
    }
    let bytes = serde_json::to_vec(&canonical).map_err(|error| {
        AhlFeedError::Validation(format!("serialize preseason facts overlay: {error}"))
    })?;
    Ok(format!("sha256:{:x}", Sha256::digest(bytes)))
}

impl AhlPreseasonFactsCandidateStatus {
    fn ordinal(self) -> u8 {
        match self {
            Self::Candidate => 0,
            Self::IdentityBlocked => 1,
            Self::NotAssigned => 2,
            Self::ProjectedNhlRoster => 3,
            Self::Departed => 4,
            Self::OtherLeague => 5,
        }
    }
}

fn team_counts(players: &[AhlPreseasonFactsPlayerRow]) -> AhlPreseasonFactsTeamCounts {
    let candidates = players
        .iter()
        .filter(|player| player.status == AhlPreseasonFactsCandidateStatus::Candidate)
        .count();
    let count_blocker = |blocker| {
        players
            .iter()
            .filter(|player| player.blockers.contains(&blocker))
            .count()
    };
    AhlPreseasonFactsTeamCounts {
        players: players.len(),
        candidates,
        facts_ready_candidates: players
            .iter()
            .filter(|player| {
                player.status == AhlPreseasonFactsCandidateStatus::Candidate
                    && player.blockers.is_empty()
            })
            .count(),
        not_assigned: players
            .iter()
            .filter(|player| player.status == AhlPreseasonFactsCandidateStatus::NotAssigned)
            .count(),
        projected_nhl_roster: players
            .iter()
            .filter(|player| player.status == AhlPreseasonFactsCandidateStatus::ProjectedNhlRoster)
            .count(),
        explicit_departures: players
            .iter()
            .filter(|player| {
                matches!(
                    player.status,
                    AhlPreseasonFactsCandidateStatus::Departed
                        | AhlPreseasonFactsCandidateStatus::OtherLeague
                )
            })
            .count(),
        identity_blocked: count_blocker(AhlPreseasonFactBlocker::IdentityReview),
        missing_assignment_authority: count_blocker(AhlPreseasonFactBlocker::AssignmentAuthority),
        missing_organization_status: count_blocker(AhlPreseasonFactBlocker::OrganizationStatus),
        missing_waiver_clearance: count_blocker(AhlPreseasonFactBlocker::WaiverClearance),
        missing_exact_position: count_blocker(AhlPreseasonFactBlocker::ExactPosition),
        missing_projected_score: count_blocker(AhlPreseasonFactBlocker::ProjectedScore),
        missing_prospect_status: count_blocker(AhlPreseasonFactBlocker::ProspectStatus),
        missing_recall_readiness: count_blocker(AhlPreseasonFactBlocker::RecallReadiness),
        missing_professional_games: count_blocker(AhlPreseasonFactBlocker::ProfessionalGames),
        missing_development_rule_qualification: count_blocker(
            AhlPreseasonFactBlocker::DevelopmentRuleQualification,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ahl_professional_games::{
            AhlProfessionalGameLedgerView, AhlProfessionalGamePlayerRow,
            AhlProfessionalGamePolicyAuthority,
        },
        ahl_rollover::{
            AhlPreseasonLeagueRolloverView, AhlPreseasonRolloverCountsView,
            AhlPreseasonRolloverPlayerView, AhlPreseasonRolloverView,
        },
    };

    fn rollover() -> AhlPreseasonLeagueRolloverView {
        AhlPreseasonLeagueRolloverView {
            schema: AHL_PRESEASON_LEAGUE_ROLLOVER_SCHEMA.to_owned(),
            prior_season: 20252026,
            target_season: 20262027,
            teams_requested: 1,
            teams_built: 1,
            teams_projection_ready: 0,
            rollovers: vec![AhlPreseasonRolloverView {
                schema: crate::ahl_rollover::AHL_PRESEASON_ROLLOVER_SCHEMA.to_owned(),
                nhl_team: "NYR".to_owned(),
                ahl_team: "Hartford Wolf Pack".to_owned(),
                prior_season: 20252026,
                target_season: 20262027,
                as_of: "2026-07-28".to_owned(),
                source_urls: vec!["https://example.com/camp".to_owned()],
                counts: AhlPreseasonRolloverCountsView {
                    prior_roster_players: 1,
                    current_camp_players: 1,
                    reconciled_players: 1,
                    unresolved_prior_identities: 0,
                    prior_players_needing_organization_review: 0,
                    waiver_gated_candidates: 0,
                    projectable_forwards: 1,
                    projectable_defensemen: 0,
                    projectable_goalies: 0,
                    forwards_needed: 11,
                    defensemen_needed: 6,
                    goalies_needed: 2,
                    projection_ready: false,
                },
                players: vec![AhlPreseasonRolloverPlayerView {
                    nhl_player_id: Some(1),
                    prior_provider_player_id: Some("p1".to_owned()),
                    display_name: "Player One".to_owned(),
                    position_group: AhlPreseasonPositionGroup::Forward,
                    primary_position: Some(Position::LeftWing),
                    eligible_positions: vec![Position::LeftWing, Position::Center],
                    origins: vec![
                        AhlPreseasonRolloverOrigin::PriorAffiliate,
                        AhlPreseasonRolloverOrigin::CurrentCamp,
                    ],
                    identity_reviewed: true,
                    organization_decision: None,
                    camp_make_probability: Some(0.1),
                    camp_cut_probability: Some(0.9),
                    modal_nhl_roster: false,
                    waiver_exempt: Some(true),
                    projected_score: Some(42.0),
                    projectable_affiliate_candidate: true,
                    blockers: Vec::new(),
                }],
                disclosures: Vec::new(),
            }],
            failures: Vec::new(),
            disclosures: Vec::new(),
        }
    }

    fn ledger(authority: AhlProfessionalGamePolicyAuthority) -> AhlProfessionalGameLedgerView {
        AhlProfessionalGameLedgerView {
            schema: AHL_PROFESSIONAL_GAME_LEDGER_SCHEMA.to_owned(),
            policy_id: "policy.v1".to_owned(),
            policy_authority_status: authority,
            prior_season: 20252026,
            target_season: 20262027,
            development_rule_effective_season: 20262027,
            age_qualification_effective_season: Some(20262027),
            european_elite_youth_exemption_effective_season: Some(20262027),
            as_of: "2026-07-28".to_owned(),
            threshold: 260,
            career_store_fetched_at: "2026-07-28T00:00:00Z".to_owned(),
            source_fingerprint: "sha256:test".to_owned(),
            canonical_players: 1,
            complete_players: 1,
            missing_histories: 0,
            unresolved_players: 0,
            players: vec![AhlProfessionalGamePlayerRow {
                nhl_player_id: 1,
                display_name: "Player One".to_owned(),
                affiliate_appearances: 1,
                official_position: Some(Position::LeftWing),
                professional_games_at_season_start: Some(100),
                within_game_threshold: Some(true),
                birth_date: Some("2000-01-01".to_owned()),
                age_at_policy_cutoff: Some(26),
                automatically_age_qualified: Some(false),
                development_rule_qualified: (authority
                    == AhlProfessionalGamePolicyAuthority::Final)
                    .then_some(true),
                included_leagues: Vec::new(),
                exempted_european_elite_leagues: Vec::new(),
                excluded_leagues: Vec::new(),
                unresolved_professional_leagues: Vec::new(),
                blockers: Vec::new(),
            }],
            disclosures: Vec::new(),
        }
    }

    #[test]
    fn workboard_preserves_positions_and_names_every_missing_authority() {
        let board = build_ahl_preseason_league_facts_workboard(
            &rollover(),
            &ledger(AhlProfessionalGamePolicyAuthority::Provisional),
        )
        .unwrap();
        assert_eq!(board.teams, 1);
        assert_eq!(board.candidates, 1);
        assert_eq!(board.facts_ready_candidates, 0);
        let row = &board.team_workboards[0].players[0];
        assert_eq!(
            row.eligible_positions,
            [Position::LeftWing, Position::Center]
        );
        assert_eq!(row.professional_games_at_season_start, Some(100));
        assert!(row
            .blockers
            .contains(&AhlPreseasonFactBlocker::AssignmentAuthority));
        assert!(row
            .blockers
            .contains(&AhlPreseasonFactBlocker::ProspectStatus));
        assert!(row
            .blockers
            .contains(&AhlPreseasonFactBlocker::RecallReadiness));
        assert!(row
            .blockers
            .contains(&AhlPreseasonFactBlocker::DevelopmentRuleQualification));
        assert!(!row
            .blockers
            .contains(&AhlPreseasonFactBlocker::ExactPosition));
    }

    #[test]
    fn final_rule_authority_removes_only_its_own_blocker() {
        let board = build_ahl_preseason_league_facts_workboard(
            &rollover(),
            &ledger(AhlProfessionalGamePolicyAuthority::Final),
        )
        .unwrap();
        let row = &board.team_workboards[0].players[0];
        assert_eq!(row.development_rule_qualified, Some(true));
        assert!(!row
            .blockers
            .contains(&AhlPreseasonFactBlocker::DevelopmentRuleQualification));
        assert!(row
            .blockers
            .contains(&AhlPreseasonFactBlocker::AssignmentAuthority));
    }

    #[test]
    fn official_landing_position_fills_generic_prior_affiliate_position() {
        let mut rollover = rollover();
        rollover.rollovers[0].players[0].primary_position = None;
        rollover.rollovers[0].players[0].eligible_positions.clear();
        let board = build_ahl_preseason_league_facts_workboard(
            &rollover,
            &ledger(AhlProfessionalGamePolicyAuthority::Final),
        )
        .unwrap();
        let row = &board.team_workboards[0].players[0];
        assert_eq!(row.primary_position, Some(Position::LeftWing));
        assert_eq!(row.eligible_positions, [Position::LeftWing]);
        assert!(!row
            .blockers
            .contains(&AhlPreseasonFactBlocker::ExactPosition));
    }

    fn overlay(
        board: &AhlPreseasonLeagueFactsWorkboardView,
        assigned_to_affiliate: bool,
    ) -> AhlPreseasonLeagueFactsOverlay {
        AhlPreseasonLeagueFactsOverlay {
            schema: AHL_PRESEASON_LEAGUE_FACTS_OVERLAY_SCHEMA.to_owned(),
            prior_season: board.prior_season,
            target_season: board.target_season,
            workboard_fingerprint: board.source_fingerprint.clone(),
            draft: false,
            reviewer: Some("facts-reviewer".to_owned()),
            reviewed_at: Some("2026-07-28T12:00:00Z".to_owned()),
            rows: vec![AhlPreseasonPlayerFactsOverlayRow {
                nhl_team: "NYR".to_owned(),
                nhl_player_id: 1,
                primary_position: None,
                eligible_positions: None,
                projected_score: None,
                prospect: Some(false),
                recall_readiness: Some(0.7),
                assigned_to_affiliate: Some(assigned_to_affiliate),
                waiver_cleared: None,
                source_urls: vec!["https://example.com/assignment".to_owned()],
                note: "Reviewed assignment and organization facts".to_owned(),
            }],
        }
    }

    #[test]
    fn finalized_overlay_clears_only_explicit_matching_blockers() {
        let board = build_ahl_preseason_league_facts_workboard(
            &rollover(),
            &ledger(AhlProfessionalGamePolicyAuthority::Final),
        )
        .unwrap();
        let applied =
            apply_ahl_preseason_league_facts_overlay(&board, &overlay(&board, true)).unwrap();
        let player = &applied.workboard.team_workboards[0].players[0];
        assert_eq!(player.prospect, Some(false));
        assert_eq!(player.recall_readiness, Some(0.7));
        assert_eq!(player.assigned_to_affiliate, Some(true));
        assert!(player.blockers.is_empty());
        assert_eq!(applied.facts_ready_candidates, 1);
        assert_ne!(
            applied.source_workboard_fingerprint,
            applied.workboard.source_fingerprint
        );
    }

    #[test]
    fn reviewed_not_assigned_decision_removes_candidate_without_relabeling() {
        let board = build_ahl_preseason_league_facts_workboard(
            &rollover(),
            &ledger(AhlProfessionalGamePolicyAuthority::Provisional),
        )
        .unwrap();
        let applied =
            apply_ahl_preseason_league_facts_overlay(&board, &overlay(&board, false)).unwrap();
        let team = &applied.workboard.team_workboards[0];
        assert_eq!(
            team.players[0].status,
            AhlPreseasonFactsCandidateStatus::NotAssigned
        );
        assert!(team.players[0].blockers.is_empty());
        assert_eq!(team.players[0].prospect, Some(false));
        assert_eq!(team.players[0].recall_readiness, Some(0.7));
        assert_eq!(team.counts.candidates, 0);
        assert_eq!(team.counts.not_assigned, 1);
    }

    #[test]
    fn overlay_rejects_stale_workboard_binding_and_draft_authority() {
        let board = build_ahl_preseason_league_facts_workboard(
            &rollover(),
            &ledger(AhlProfessionalGamePolicyAuthority::Final),
        )
        .unwrap();
        let mut facts = overlay(&board, true);
        facts.workboard_fingerprint = "sha256:stale".to_owned();
        assert!(apply_ahl_preseason_league_facts_overlay(&board, &facts).is_err());
        facts.workboard_fingerprint = board.source_fingerprint.clone();
        facts.draft = true;
        assert!(apply_ahl_preseason_league_facts_overlay(&board, &facts).is_err());
    }

    #[test]
    fn overlay_draft_exactly_covers_canonical_candidates_without_claiming_facts() {
        let board = build_ahl_preseason_league_facts_workboard(
            &rollover(),
            &ledger(AhlProfessionalGamePolicyAuthority::Final),
        )
        .unwrap();
        let draft = build_ahl_preseason_league_facts_overlay_draft(&board).unwrap();
        assert!(draft.draft);
        assert_eq!(draft.workboard_fingerprint, board.source_fingerprint);
        assert_eq!(draft.rows.len(), 1);
        assert_eq!(draft.rows[0].nhl_player_id, 1);
        assert!(draft.rows[0].source_urls.is_empty());
        assert!(draft.rows[0].assigned_to_affiliate.is_none());
    }

    fn facts_ready_application() -> AhlPreseasonLeagueFactsApplicationView {
        let board = build_ahl_preseason_league_facts_workboard(
            &rollover(),
            &ledger(AhlProfessionalGamePolicyAuthority::Final),
        )
        .unwrap();
        let mut application =
            apply_ahl_preseason_league_facts_overlay(&board, &overlay(&board, true)).unwrap();
        let template = application.workboard.team_workboards[0].players[0].clone();
        let mut players = Vec::new();
        for id in 1..=20 {
            let mut player = template.clone();
            player.nhl_player_id = Some(id);
            player.display_name = format!("Player {id}");
            player.position_group = if id <= 12 {
                AhlPreseasonPositionGroup::Forward
            } else if id <= 18 {
                AhlPreseasonPositionGroup::Defense
            } else {
                AhlPreseasonPositionGroup::Goalie
            };
            player.primary_position = Some(if id <= 4 {
                Position::Center
            } else if id <= 12 {
                Position::LeftWing
            } else if id <= 18 {
                Position::Defense
            } else {
                Position::Goalie
            });
            player.eligible_positions = if id <= 12 {
                vec![player.primary_position.unwrap(), Position::Center]
            } else {
                vec![player.primary_position.unwrap()]
            };
            player.projected_score = Some(100.0 - f64::from(id));
            player.prospect = Some(true);
            player.recall_readiness = Some(0.5);
            player.assigned_to_affiliate = Some(true);
            player.waiver_cleared = Some(true);
            player.professional_games_at_season_start = (id <= 18).then_some(100);
            player.development_rule_qualified = (id <= 18).then_some(true);
            player.blockers.clear();
            players.push(player);
        }
        application.workboard.team_workboards[0].players = players;
        recompute_workboard(&mut application.workboard).unwrap();
        application.workboard.source_fingerprint =
            fingerprint_workboard(&application.workboard).unwrap();
        application.candidates = application.workboard.candidates;
        application.facts_ready_candidates = application.workboard.facts_ready_candidates;
        application.blocker_counts = application.workboard.blocker_counts.clone();
        application
    }

    #[test]
    fn facts_ready_team_lowers_through_canonical_affiliate_builder() {
        let application = facts_ready_application();
        let view = build_ahl_preseason_league_projection_inputs(
            &application,
            &AhlDevelopmentRuleInput::default(),
        )
        .unwrap();
        assert_eq!(view.teams_requested, 1);
        assert_eq!(view.teams_built, 1);
        assert!(view.failures.is_empty());
        assert_eq!(view.inputs[0].players.len(), 20);
        assert_eq!(
            view.inputs[0].pool_authority.kind,
            AhlRosterPoolAuthorityKind::PreseasonProjection
        );
    }

    #[test]
    fn lowering_retains_team_failure_when_roster_shape_is_incomplete() {
        let mut application = facts_ready_application();
        application.workboard.team_workboards[0]
            .players
            .retain(|player| player.nhl_player_id != Some(20));
        recompute_workboard(&mut application.workboard).unwrap();
        application.workboard.source_fingerprint =
            fingerprint_workboard(&application.workboard).unwrap();
        application.candidates = application.workboard.candidates;
        application.facts_ready_candidates = application.workboard.facts_ready_candidates;
        application.blocker_counts = application.workboard.blocker_counts.clone();
        let view = build_ahl_preseason_league_projection_inputs(
            &application,
            &AhlDevelopmentRuleInput::default(),
        )
        .unwrap();
        assert_eq!(view.teams_built, 0);
        assert_eq!(view.failures.len(), 1);
        assert!(view.failures[0].reason.contains("two assigned goalies"));
    }

    #[test]
    fn lowering_rejects_nonfinal_rule_authority() {
        let mut application = facts_ready_application();
        application.workboard.professional_game_policy_authority = "provisional".to_owned();
        application.workboard.source_fingerprint =
            fingerprint_workboard(&application.workboard).unwrap();
        assert!(build_ahl_preseason_league_projection_inputs(
            &application,
            &AhlDevelopmentRuleInput::default()
        )
        .is_err());
    }
}
