//! Portable team behavior evidence, calibration, and ranking.

use std::collections::{BTreeMap, BTreeSet};

use icelines_domain_kit::teams::is_uppercase_team_abbreviation as valid_team;
use serde::{Deserialize, Serialize};

use crate::view_context::EvidenceLabel;

pub const TEAM_DECISION_PROFILE_SCHEMA: &str = "team_decision_profile.v1";
pub const TEAM_BEHAVIOR_CALIBRATION_SCHEMA: &str = "team_behavior_calibration.v1";
pub const TEAM_BEHAVIOR_RANKING_SCHEMA: &str = "team_behavior_ranking.v1";
pub const TEAM_BEHAVIOR_RESEARCH_SCHEMA: &str = "team_behavior_research.v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorTraitView {
    /// Signed tendency from -1 (strongly avoids) through +1 (strongly favors).
    pub value: f64,
    pub evidence_games: u32,
    pub evidence_label: EvidenceLabel,
}

impl BehaviorTraitView {
    pub fn effective_value(&self) -> f64 {
        let games = f64::from(self.evidence_games);
        self.value * games / (games + 20.0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeneralManagerBehaviorProfile {
    pub rookie_opportunity: BehaviorTraitView,
    pub veteran_preference: BehaviorTraitView,
    pub waiver_asset_protection: BehaviorTraitView,
    pub trade_aggression: BehaviorTraitView,
    pub deadline_buying_bias: BehaviorTraitView,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ManagerBehaviorProfile {
    pub matchup_intensity: BehaviorTraitView,
    pub tactical_adaptability: BehaviorTraitView,
    pub lineup_patience: BehaviorTraitView,
    pub position_flexibility: BehaviorTraitView,
    pub physical_fourth_line_preference: BehaviorTraitView,
    pub four_line_usage: BehaviorTraitView,
    pub fatigue_rotation: BehaviorTraitView,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamDecisionProfile {
    pub schema: String,
    pub id: String,
    pub team: String,
    pub season: u32,
    pub general_manager: GeneralManagerBehaviorProfile,
    pub manager: ManagerBehaviorProfile,
    #[serde(default)]
    pub disclosures: Vec<String>,
}

impl TeamDecisionProfile {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != TEAM_DECISION_PROFILE_SCHEMA {
            return Err("team decision profile has an unsupported schema".to_owned());
        }
        if self.id.trim().is_empty() || !valid_team(&self.team) {
            return Err("team decision profile requires an id and NHL team".to_owned());
        }
        for trait_value in self.traits() {
            if !trait_value.value.is_finite() || !(-1.0..=1.0).contains(&trait_value.value) {
                return Err("behavior trait values must be finite and between -1 and 1".to_owned());
            }
        }
        Ok(())
    }

    fn traits(&self) -> [&BehaviorTraitView; 12] {
        [
            &self.general_manager.rookie_opportunity,
            &self.general_manager.veteran_preference,
            &self.general_manager.waiver_asset_protection,
            &self.general_manager.trade_aggression,
            &self.general_manager.deadline_buying_bias,
            &self.manager.matchup_intensity,
            &self.manager.tactical_adaptability,
            &self.manager.lineup_patience,
            &self.manager.position_flexibility,
            &self.manager.physical_fourth_line_preference,
            &self.manager.four_line_usage,
            &self.manager.fatigue_rotation,
        ]
    }

    fn trait_mut(&mut self, key: &str) -> Option<&mut BehaviorTraitView> {
        match key {
            "rookie_opportunity" => Some(&mut self.general_manager.rookie_opportunity),
            "veteran_preference" => Some(&mut self.general_manager.veteran_preference),
            "waiver_asset_protection" => Some(&mut self.general_manager.waiver_asset_protection),
            "trade_aggression" => Some(&mut self.general_manager.trade_aggression),
            "deadline_buying_bias" => Some(&mut self.general_manager.deadline_buying_bias),
            "matchup_intensity" => Some(&mut self.manager.matchup_intensity),
            "tactical_adaptability" => Some(&mut self.manager.tactical_adaptability),
            "lineup_patience" => Some(&mut self.manager.lineup_patience),
            "position_flexibility" => Some(&mut self.manager.position_flexibility),
            "physical_fourth_line_preference" => {
                Some(&mut self.manager.physical_fourth_line_preference)
            }
            "four_line_usage" => Some(&mut self.manager.four_line_usage),
            "fatigue_rotation" => Some(&mut self.manager.fatigue_rotation),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeadershipRole {
    GeneralManager,
    HeadCoach,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeadershipTenureInput {
    pub person_id: String,
    pub person_name: String,
    pub role: LeadershipRole,
    pub team: String,
    pub started_on: String,
    #[serde(default)]
    pub ended_on: Option<String>,
    pub source_url: String,
    pub source_title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorResearchMarkerInput {
    pub marker_id: String,
    pub person_id: String,
    pub role: LeadershipRole,
    pub trait_key: String,
    /// Signed directional marker from -1 through +1.
    pub value: f64,
    /// Editorial confidence from 0 through 1. Research never becomes confirmed.
    pub confidence: f64,
    pub published_on: String,
    pub source_url: String,
    pub source_title: String,
    /// IceLines-authored paraphrase; source quotations are not stored here.
    pub evidence_summary: String,
    #[serde(default)]
    pub observed_team: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorResearchInput {
    pub schema: String,
    pub team: String,
    pub target_season: u32,
    pub as_of: String,
    pub leadership: Vec<LeadershipTenureInput>,
    pub markers: Vec<BehaviorResearchMarkerInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorResearchMarkerDecisionView {
    pub marker_id: String,
    pub accepted: bool,
    pub reason: String,
    pub effective_weight: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorResearchTraitView {
    pub trait_key: String,
    pub base_value: Option<f64>,
    pub researched_value: Option<f64>,
    pub blended_value: Option<f64>,
    pub marker_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorResearchView {
    pub schema: String,
    pub team: String,
    pub target_season: u32,
    pub as_of: String,
    pub active_general_manager: Option<LeadershipTenureInput>,
    pub active_head_coach: Option<LeadershipTenureInput>,
    pub base_profile: TeamDecisionProfile,
    pub enriched_profile: TeamDecisionProfile,
    pub marker_decisions: Vec<BehaviorResearchMarkerDecisionView>,
    pub traits: Vec<BehaviorResearchTraitView>,
    pub disclosures: Vec<String>,
}

/// Apply citation-backed leadership research without allowing prose markers to
/// overpower observed team behavior. Markers attach to the person currently in
/// the role, so a coaching or GM change automatically retires predecessor lore.
pub fn apply_team_behavior_research(
    base: &TeamDecisionProfile,
    input: &TeamBehaviorResearchInput,
) -> Result<TeamBehaviorResearchView, String> {
    use chrono::NaiveDate;

    base.validate()?;
    if input.schema != TEAM_BEHAVIOR_RESEARCH_SCHEMA
        || input.team != base.team
        || input.target_season != base.season
    {
        return Err("behavior research must match the base team and target season".to_owned());
    }
    let as_of = NaiveDate::parse_from_str(&input.as_of, "%Y-%m-%d")
        .map_err(|_| "behavior research requires an ISO as-of date".to_owned())?;
    let active = |role| -> Result<Option<LeadershipTenureInput>, String> {
        let matches = input
            .leadership
            .iter()
            .filter(|row| {
                row.team == input.team
                    && row.role == role
                    && tenure_contains(row, as_of).unwrap_or(false)
            })
            .cloned()
            .collect::<Vec<_>>();
        if matches.len() > 1 {
            Err("leadership timeline has overlapping active tenures".to_owned())
        } else {
            Ok(matches.into_iter().next())
        }
    };
    for tenure in &input.leadership {
        validate_tenure(tenure)?;
    }
    let active_general_manager = active(LeadershipRole::GeneralManager)?;
    let active_head_coach = active(LeadershipRole::HeadCoach)?;
    let mut enriched_profile = base.clone();
    enriched_profile.id = format!("{}-researched-{}", base.id, input.as_of);
    let mut marker_decisions = Vec::new();
    let mut accepted: BTreeMap<String, Vec<(&BehaviorResearchMarkerInput, f64)>> = BTreeMap::new();
    for marker in &input.markers {
        validate_marker(marker, as_of)?;
        let leader = match marker.role {
            LeadershipRole::GeneralManager => active_general_manager.as_ref(),
            LeadershipRole::HeadCoach => active_head_coach.as_ref(),
        };
        let role_accepts_trait = role_trait_keys(marker.role).contains(&marker.trait_key.as_str());
        let published = NaiveDate::parse_from_str(&marker.published_on, "%Y-%m-%d")
            .expect("validated marker date");
        let age_days = (as_of - published).num_days().max(0) as f64;
        let recency = (1.0 - age_days / (365.25 * 8.0)).clamp(0.15, 1.0);
        let weight = marker.confidence * recency;
        let (accepted_marker, reason) = if !role_accepts_trait {
            (
                false,
                "trait does not belong to the marker's leadership role",
            )
        } else if leader.is_none() {
            (false, "no active leader is established for this role")
        } else if leader.is_some_and(|row| row.person_id != marker.person_id) {
            (
                false,
                "marker belongs to a predecessor, not the active leader",
            )
        } else {
            (true, "citation-backed marker applies to the active leader")
        };
        if accepted_marker {
            accepted
                .entry(marker.trait_key.clone())
                .or_default()
                .push((marker, weight));
        }
        marker_decisions.push(BehaviorResearchMarkerDecisionView {
            marker_id: marker.marker_id.clone(),
            accepted: accepted_marker,
            reason: reason.to_owned(),
            effective_weight: if accepted_marker { weight } else { 0.0 },
        });
    }
    let mut traits = Vec::new();
    for key in behavior_trait_keys() {
        let base_trait = base
            .traits()
            .into_iter()
            .zip(behavior_trait_keys())
            .find_map(|(value, candidate)| (candidate == key).then_some(value))
            .expect("known trait key");
        let markers = accepted.get(key);
        let (researched_value, marker_weight, marker_ids) =
            markers.map_or((None, 0.0, Vec::new()), |rows| {
                let total_weight = rows.iter().map(|(_, weight)| weight).sum::<f64>();
                let value = (total_weight > 0.0).then(|| {
                    rows.iter()
                        .map(|(marker, weight)| marker.value * weight)
                        .sum::<f64>()
                        / total_weight
                });
                (
                    value,
                    total_weight,
                    rows.iter()
                        .map(|(marker, _)| marker.marker_id.clone())
                        .collect(),
                )
            });
        let base_value =
            (base_trait.evidence_label != EvidenceLabel::NoRead).then_some(base_trait.value);
        let blended_value = match (base_value, researched_value) {
            (Some(base_value), Some(researched_value)) => {
                let research_share = (marker_weight * 0.12).clamp(0.0, 0.25);
                Some(base_value * (1.0 - research_share) + researched_value * research_share)
            }
            (None, Some(researched_value)) => Some(researched_value),
            (Some(base_value), None) => Some(base_value),
            (None, None) => None,
        };
        if let Some(value) = blended_value {
            let target = enriched_profile.trait_mut(key).expect("known trait key");
            if base_value.is_none() {
                target.evidence_games = (marker_weight * 20.0).round().max(1.0) as u32;
                target.evidence_label = EvidenceLabel::Reported;
            }
            target.value = value.clamp(-1.0, 1.0);
        }
        traits.push(BehaviorResearchTraitView {
            trait_key: key.to_owned(),
            base_value,
            researched_value,
            blended_value,
            marker_ids,
        });
    }
    enriched_profile.disclosures.push(
        "Citation-backed leadership markers are person-bound, recency-decayed, and capped at a 25% share when observed behavior exists."
            .to_owned(),
    );
    Ok(TeamBehaviorResearchView {
        schema: TEAM_BEHAVIOR_RESEARCH_SCHEMA.to_owned(),
        team: input.team.clone(),
        target_season: input.target_season,
        as_of: input.as_of.clone(),
        active_general_manager,
        active_head_coach,
        base_profile: base.clone(),
        enriched_profile,
        marker_decisions,
        traits,
        disclosures: vec![
            "Research summaries are IceLines paraphrases with direct source URLs; quotations are not retained in the profile.".to_owned(),
            "A new GM or head coach retires predecessor markers automatically; the new leader may carry their own dated markers from prior teams.".to_owned(),
            "Reported leadership markers describe tendencies and controversies, not moral or performance scores.".to_owned(),
        ],
    })
}

fn role_trait_keys(role: LeadershipRole) -> &'static [&'static str] {
    match role {
        LeadershipRole::GeneralManager => &[
            "rookie_opportunity",
            "veteran_preference",
            "waiver_asset_protection",
            "trade_aggression",
            "deadline_buying_bias",
        ],
        LeadershipRole::HeadCoach => &[
            "matchup_intensity",
            "tactical_adaptability",
            "lineup_patience",
            "position_flexibility",
            "physical_fourth_line_preference",
            "four_line_usage",
            "fatigue_rotation",
        ],
    }
}

fn validate_tenure(tenure: &LeadershipTenureInput) -> Result<(), String> {
    use chrono::NaiveDate;
    let start = NaiveDate::parse_from_str(&tenure.started_on, "%Y-%m-%d")
        .map_err(|_| "leadership tenure requires an ISO start date".to_owned())?;
    let end = tenure
        .ended_on
        .as_deref()
        .map(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d"))
        .transpose()
        .map_err(|_| "leadership tenure requires an ISO end date".to_owned())?;
    if tenure.person_id.trim().is_empty()
        || tenure.person_name.trim().is_empty()
        || !valid_team(&tenure.team)
        || !tenure.source_url.starts_with("https://")
        || tenure.source_title.trim().is_empty()
        || end.is_some_and(|end| end < start)
    {
        return Err(
            "leadership tenure requires valid identity, dates, team, and citation".to_owned(),
        );
    }
    Ok(())
}

fn tenure_contains(
    tenure: &LeadershipTenureInput,
    date: chrono::NaiveDate,
) -> Result<bool, String> {
    use chrono::NaiveDate;
    let start = NaiveDate::parse_from_str(&tenure.started_on, "%Y-%m-%d")
        .map_err(|_| "leadership tenure requires an ISO start date".to_owned())?;
    let end = tenure
        .ended_on
        .as_deref()
        .map(|value| NaiveDate::parse_from_str(value, "%Y-%m-%d"))
        .transpose()
        .map_err(|_| "leadership tenure requires an ISO end date".to_owned())?;
    Ok(date >= start && end.is_none_or(|end| date <= end))
}

fn validate_marker(
    marker: &BehaviorResearchMarkerInput,
    as_of: chrono::NaiveDate,
) -> Result<(), String> {
    use chrono::NaiveDate;
    let published = NaiveDate::parse_from_str(&marker.published_on, "%Y-%m-%d")
        .map_err(|_| "research marker requires an ISO publication date".to_owned())?;
    if marker.marker_id.trim().is_empty()
        || marker.person_id.trim().is_empty()
        || !marker.value.is_finite()
        || !(-1.0..=1.0).contains(&marker.value)
        || !marker.confidence.is_finite()
        || !(0.0..=1.0).contains(&marker.confidence)
        || published > as_of
        || !marker.source_url.starts_with("https://")
        || marker.source_title.trim().is_empty()
        || marker.evidence_summary.trim().is_empty()
    {
        return Err(
            "research marker requires bounded values, an as-of-safe date, and a citation"
                .to_owned(),
        );
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorSignalObservation {
    /// League-relative signed observation from -1 through +1.
    pub value: f64,
    /// Decisions, games, or deployment opportunities supporting the signal.
    pub opportunities: u32,
    pub evidence_label: EvidenceLabel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelativeBehaviorCountFact {
    pub team_successes: u32,
    pub team_opportunities: u32,
    pub league_successes: u32,
    pub league_opportunities: u32,
    pub evidence_label: EvidenceLabel,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorSeasonFactsInput {
    pub season: u32,
    #[serde(default)]
    pub rookie_opening_roster_decisions: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub veteran_retention_decisions: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub waiver_protection_decisions: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub trade_activity_opportunities: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub deadline_buy_decisions: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub hard_match_deployments: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub opponent_specific_adjustments: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub lineup_continuity_decisions: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub off_position_deployments: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub physical_fourth_line_deployments: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub balanced_four_line_games: Option<RelativeBehaviorCountFact>,
    #[serde(default)]
    pub fatigue_rotation_games: Option<RelativeBehaviorCountFact>,
}

pub fn build_team_behavior_season_observation(
    facts: &TeamBehaviorSeasonFactsInput,
) -> Result<TeamBehaviorSeasonObservation, String> {
    let convert = |fact: &Option<RelativeBehaviorCountFact>| {
        fact.as_ref().map(relative_behavior_signal).transpose()
    };
    Ok(TeamBehaviorSeasonObservation {
        season: facts.season,
        rookie_opportunity: convert(&facts.rookie_opening_roster_decisions)?,
        veteran_preference: convert(&facts.veteran_retention_decisions)?,
        waiver_asset_protection: convert(&facts.waiver_protection_decisions)?,
        trade_aggression: convert(&facts.trade_activity_opportunities)?,
        deadline_buying_bias: convert(&facts.deadline_buy_decisions)?,
        matchup_intensity: convert(&facts.hard_match_deployments)?,
        tactical_adaptability: convert(&facts.opponent_specific_adjustments)?,
        lineup_patience: convert(&facts.lineup_continuity_decisions)?,
        position_flexibility: convert(&facts.off_position_deployments)?,
        physical_fourth_line_preference: convert(&facts.physical_fourth_line_deployments)?,
        four_line_usage: convert(&facts.balanced_four_line_games)?,
        fatigue_rotation: convert(&facts.fatigue_rotation_games)?,
    })
}

fn relative_behavior_signal(
    fact: &RelativeBehaviorCountFact,
) -> Result<BehaviorSignalObservation, String> {
    if fact.team_opportunities == 0
        || fact.league_opportunities == 0
        || fact.team_successes > fact.team_opportunities
        || fact.league_successes > fact.league_opportunities
        || fact.evidence_label == EvidenceLabel::Simulated
    {
        return Err(
            "behavior count facts require valid non-simulated success/opportunity counts"
                .to_owned(),
        );
    }
    let team_rate = f64::from(fact.team_successes) / f64::from(fact.team_opportunities);
    let league_rate = f64::from(fact.league_successes) / f64::from(fact.league_opportunities);
    Ok(BehaviorSignalObservation {
        value: ((team_rate - league_rate) * 2.0).clamp(-1.0, 1.0),
        opportunities: fact.team_opportunities,
        evidence_label: fact.evidence_label,
    })
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorSeasonObservation {
    pub season: u32,
    #[serde(default)]
    pub rookie_opportunity: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub veteran_preference: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub waiver_asset_protection: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub trade_aggression: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub deadline_buying_bias: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub matchup_intensity: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub tactical_adaptability: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub lineup_patience: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub position_flexibility: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub physical_fourth_line_preference: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub four_line_usage: Option<BehaviorSignalObservation>,
    #[serde(default)]
    pub fatigue_rotation: Option<BehaviorSignalObservation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorCalibrationInput {
    pub team: String,
    pub target_season: u32,
    /// One, two, or three completed seasons before `target_season`.
    pub window_seasons: u8,
    pub observations: Vec<TeamBehaviorSeasonObservation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BehaviorTraitCalibrationRow {
    pub trait_key: String,
    pub seasons_used: Vec<u32>,
    pub calibrated_value: f64,
    pub effective_value: f64,
    pub opportunities: u32,
    pub evidence_label: EvidenceLabel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorCalibrationView {
    pub schema: String,
    pub team: String,
    pub target_season: u32,
    pub window_seasons: u8,
    pub profile: TeamDecisionProfile,
    pub traits: Vec<BehaviorTraitCalibrationRow>,
    pub warnings: Vec<String>,
    pub disclosures: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorRankingRow {
    pub trait_key: String,
    pub team: String,
    pub profile_id: String,
    pub calibrated_value: Option<f64>,
    pub effective_value: Option<f64>,
    pub evidence_opportunities: u32,
    pub evidence_label: EvidenceLabel,
    pub rank: Option<usize>,
    pub percentile: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorRankingCoverageRow {
    pub team: String,
    pub ranked_traits: usize,
    pub total_traits: usize,
    pub coverage_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorRankingView {
    pub schema: String,
    pub target_season: u32,
    pub teams: usize,
    pub rows: Vec<TeamBehaviorRankingRow>,
    pub coverage: Vec<TeamBehaviorRankingCoverageRow>,
    pub warnings: Vec<String>,
    pub disclosures: Vec<String>,
}

pub fn rank_team_decision_profiles(
    profiles: &[TeamDecisionProfile],
) -> Result<TeamBehaviorRankingView, String> {
    if profiles.is_empty() {
        return Err("team behavior ranking requires at least one profile".to_owned());
    }
    let target_season = profiles[0].season;
    let mut teams = BTreeSet::new();
    for profile in profiles {
        profile.validate()?;
        if profile.season != target_season || !teams.insert(profile.team.clone()) {
            return Err(
                "team behavior ranking requires unique teams from one target season".to_owned(),
            );
        }
    }
    let trait_keys = behavior_trait_keys();
    let mut rows = Vec::new();
    for (trait_index, trait_key) in trait_keys.iter().enumerate() {
        let mut ranked = profiles
            .iter()
            .filter_map(|profile| {
                let value = profile.traits()[trait_index];
                (value.evidence_games > 0 && value.evidence_label != EvidenceLabel::NoRead)
                    .then_some((profile, value))
            })
            .collect::<Vec<_>>();
        ranked.sort_by(|a, b| {
            b.1.effective_value()
                .total_cmp(&a.1.effective_value())
                .then_with(|| a.0.team.cmp(&b.0.team))
        });
        let ranked_count = ranked.len();
        let ranks = ranked
            .iter()
            .enumerate()
            .map(|(index, (profile, _))| (profile.team.clone(), index + 1))
            .collect::<BTreeMap<_, _>>();
        for profile in profiles {
            let value = profile.traits()[trait_index];
            let rank = ranks.get(&profile.team).copied();
            let percentile = rank.map(|rank| rank_percentile(rank, ranked_count));
            let has_read = rank.is_some();
            rows.push(TeamBehaviorRankingRow {
                trait_key: (*trait_key).to_owned(),
                team: profile.team.clone(),
                profile_id: profile.id.clone(),
                calibrated_value: has_read.then_some(value.value),
                effective_value: has_read.then(|| value.effective_value()),
                evidence_opportunities: value.evidence_games,
                evidence_label: value.evidence_label,
                rank,
                percentile,
            });
        }
    }
    for (trait_key, general_manager) in [("general_manager_index", true), ("manager_index", false)]
    {
        let mut composites = profiles
            .iter()
            .filter_map(|profile| {
                composite_trait(profile, general_manager).map(|row| (profile, row))
            })
            .collect::<Vec<_>>();
        composites.sort_by(|a, b| {
            b.1 .0
                .total_cmp(&a.1 .0)
                .then_with(|| a.0.team.cmp(&b.0.team))
        });
        let count = composites.len();
        let composite_by_team = composites
            .iter()
            .enumerate()
            .map(|(index, (profile, composite))| (profile.team.clone(), (index + 1, *composite)))
            .collect::<BTreeMap<_, _>>();
        for profile in profiles {
            let composite = composite_by_team.get(&profile.team);
            rows.push(TeamBehaviorRankingRow {
                trait_key: trait_key.to_owned(),
                team: profile.team.clone(),
                profile_id: profile.id.clone(),
                calibrated_value: composite.map(|(_, value)| value.0),
                effective_value: composite.map(|(_, value)| value.0),
                evidence_opportunities: composite.map_or(0, |(_, value)| value.1),
                evidence_label: composite
                    .map_or(EvidenceLabel::NoRead, |_| EvidenceLabel::Estimated),
                rank: composite.map(|(rank, _)| *rank),
                percentile: composite.map(|(rank, _)| rank_percentile(*rank, count)),
            });
        }
    }
    rows.sort_by(|a, b| {
        a.trait_key
            .cmp(&b.trait_key)
            .then_with(|| {
                a.rank
                    .unwrap_or(usize::MAX)
                    .cmp(&b.rank.unwrap_or(usize::MAX))
            })
            .then_with(|| a.team.cmp(&b.team))
    });
    let mut coverage = profiles
        .iter()
        .map(|profile| {
            let ranked_traits = profile
                .traits()
                .iter()
                .filter(|value| {
                    value.evidence_games > 0 && value.evidence_label != EvidenceLabel::NoRead
                })
                .count();
            TeamBehaviorRankingCoverageRow {
                team: profile.team.clone(),
                ranked_traits,
                total_traits: trait_keys.len(),
                coverage_pct: ranked_traits as f64 / trait_keys.len() as f64 * 100.0,
            }
        })
        .collect::<Vec<_>>();
    coverage.sort_by(|a, b| a.team.cmp(&b.team));
    let incomplete = coverage
        .iter()
        .filter(|row| row.ranked_traits < row.total_traits)
        .map(|row| row.team.clone())
        .collect::<Vec<_>>();
    let warnings = (!incomplete.is_empty())
        .then(|| {
            format!(
                "Incomplete behavior coverage for: {}",
                incomplete.join(", ")
            )
        })
        .into_iter()
        .collect();
    Ok(TeamBehaviorRankingView {
        schema: TEAM_BEHAVIOR_RANKING_SCHEMA.to_owned(),
        target_season,
        teams: profiles.len(),
        rows,
        coverage,
        warnings,
        disclosures: vec![
            "Ranks use confidence-adjusted effective trait values; raw calibrated values remain visible.".to_owned(),
            "No-read teams remain unranked rather than receiving a league-average rank.".to_owned(),
            "GM and manager composites are equal-weight summaries of available traits, not performance or quality grades.".to_owned(),
        ],
    })
}

fn behavior_trait_keys() -> [&'static str; 12] {
    [
        "rookie_opportunity",
        "veteran_preference",
        "waiver_asset_protection",
        "trade_aggression",
        "deadline_buying_bias",
        "matchup_intensity",
        "tactical_adaptability",
        "lineup_patience",
        "position_flexibility",
        "physical_fourth_line_preference",
        "four_line_usage",
        "fatigue_rotation",
    ]
}

fn composite_trait(profile: &TeamDecisionProfile, general_manager: bool) -> Option<(f64, u32)> {
    let traits = profile.traits();
    let range = if general_manager { 0..5 } else { 5..12 };
    let values = range
        .filter_map(|index| {
            let value = traits[index];
            (value.evidence_games > 0 && value.evidence_label != EvidenceLabel::NoRead)
                .then_some((value.effective_value(), value.evidence_games))
        })
        .collect::<Vec<_>>();
    (!values.is_empty()).then(|| {
        (
            values.iter().map(|value| value.0).sum::<f64>() / values.len() as f64,
            values
                .iter()
                .fold(0u32, |total, value| total.saturating_add(value.1)),
        )
    })
}

fn rank_percentile(rank: usize, count: usize) -> f64 {
    if count <= 1 {
        100.0
    } else {
        (count - rank) as f64 / (count - 1) as f64 * 100.0
    }
}

pub fn calibrate_team_decision_profile(
    input: &TeamBehaviorCalibrationInput,
) -> Result<TeamBehaviorCalibrationView, String> {
    if !valid_team(&input.team) || !(1..=3).contains(&input.window_seasons) {
        return Err("behavior calibration requires an NHL team and a 1-3 season window".to_owned());
    }
    let mut seen = BTreeSet::new();
    for season in &input.observations {
        if season.season >= input.target_season || !seen.insert(season.season) {
            return Err(
                "behavior observations must be unique seasons before the target".to_owned(),
            );
        }
        for signal in season_signals(season).into_iter().flatten() {
            if !signal.value.is_finite()
                || !(-1.0..=1.0).contains(&signal.value)
                || signal.opportunities == 0
            {
                return Err(
                    "behavior signals require -1..1 values and positive opportunities".to_owned(),
                );
            }
            if signal.evidence_label == EvidenceLabel::Simulated {
                return Err(
                    "historical behavior calibration cannot learn from simulated evidence"
                        .to_owned(),
                );
            }
        }
    }
    let mut observations = input.observations.iter().collect::<Vec<_>>();
    observations.sort_by_key(|season| std::cmp::Reverse(season.season));
    observations.truncate(usize::from(input.window_seasons));
    if observations.is_empty() {
        return Err("behavior calibration requires at least one completed season".to_owned());
    }

    let rookie = aggregate_trait("rookie_opportunity", &observations, |row| {
        row.rookie_opportunity.as_ref()
    });
    let veteran = aggregate_trait("veteran_preference", &observations, |row| {
        row.veteran_preference.as_ref()
    });
    let waiver = aggregate_trait("waiver_asset_protection", &observations, |row| {
        row.waiver_asset_protection.as_ref()
    });
    let trades = aggregate_trait("trade_aggression", &observations, |row| {
        row.trade_aggression.as_ref()
    });
    let deadline = aggregate_trait("deadline_buying_bias", &observations, |row| {
        row.deadline_buying_bias.as_ref()
    });
    let matchup = aggregate_trait("matchup_intensity", &observations, |row| {
        row.matchup_intensity.as_ref()
    });
    let adaptability = aggregate_trait("tactical_adaptability", &observations, |row| {
        row.tactical_adaptability.as_ref()
    });
    let patience = aggregate_trait("lineup_patience", &observations, |row| {
        row.lineup_patience.as_ref()
    });
    let flexibility = aggregate_trait("position_flexibility", &observations, |row| {
        row.position_flexibility.as_ref()
    });
    let physical = aggregate_trait("physical_fourth_line_preference", &observations, |row| {
        row.physical_fourth_line_preference.as_ref()
    });
    let four_lines = aggregate_trait("four_line_usage", &observations, |row| {
        row.four_line_usage.as_ref()
    });
    let fatigue = aggregate_trait("fatigue_rotation", &observations, |row| {
        row.fatigue_rotation.as_ref()
    });
    let traits = vec![
        rookie,
        veteran,
        waiver,
        trades,
        deadline,
        matchup,
        adaptability,
        patience,
        flexibility,
        physical,
        four_lines,
        fatigue,
    ];
    let trait_view = |key: &str| {
        let row = traits
            .iter()
            .find(|row| row.trait_key == key)
            .expect("all behavior traits are calibrated");
        BehaviorTraitView {
            value: row.calibrated_value,
            evidence_games: row.opportunities,
            evidence_label: row.evidence_label,
        }
    };
    let profile = TeamDecisionProfile {
        schema: TEAM_DECISION_PROFILE_SCHEMA.to_owned(),
        id: format!(
            "{}-{}-season-calibration-{}",
            input.team.to_ascii_lowercase(),
            input.window_seasons,
            input.target_season
        ),
        team: input.team.clone(),
        season: input.target_season,
        general_manager: GeneralManagerBehaviorProfile {
            rookie_opportunity: trait_view("rookie_opportunity"),
            veteran_preference: trait_view("veteran_preference"),
            waiver_asset_protection: trait_view("waiver_asset_protection"),
            trade_aggression: trait_view("trade_aggression"),
            deadline_buying_bias: trait_view("deadline_buying_bias"),
        },
        manager: ManagerBehaviorProfile {
            matchup_intensity: trait_view("matchup_intensity"),
            tactical_adaptability: trait_view("tactical_adaptability"),
            lineup_patience: trait_view("lineup_patience"),
            position_flexibility: trait_view("position_flexibility"),
            physical_fourth_line_preference: trait_view("physical_fourth_line_preference"),
            four_line_usage: trait_view("four_line_usage"),
            fatigue_rotation: trait_view("fatigue_rotation"),
        },
        disclosures: vec![
            "Profile traits are learned estimates from completed seasons, not permanent personality labels.".to_owned(),
            "The newest season receives weight 1.0, the previous 0.65, and the third 0.40; opportunity counts also govern confidence.".to_owned(),
        ],
    };
    let missing = traits
        .iter()
        .filter(|row| row.evidence_label == EvidenceLabel::NoRead)
        .map(|row| row.trait_key.clone())
        .collect::<Vec<_>>();
    let warnings = (!missing.is_empty())
        .then(|| format!("No historical read for: {}", missing.join(", ")))
        .into_iter()
        .collect();
    Ok(TeamBehaviorCalibrationView {
        schema: TEAM_BEHAVIOR_CALIBRATION_SCHEMA.to_owned(),
        team: input.team.clone(),
        target_season: input.target_season,
        window_seasons: input.window_seasons,
        profile,
        traits,
        warnings,
        disclosures: vec![
            "Only observations before the target season are accepted, preventing retrospective leakage.".to_owned(),
            "Missing signals remain neutral with no-read evidence; they are not replaced by league reputation or prose scouting.".to_owned(),
        ],
    })
}

fn aggregate_trait(
    key: &str,
    observations: &[&TeamBehaviorSeasonObservation],
    select: impl for<'a> Fn(&'a TeamBehaviorSeasonObservation) -> Option<&'a BehaviorSignalObservation>,
) -> BehaviorTraitCalibrationRow {
    let recency = [1.0, 0.65, 0.40];
    let mut weighted_value = 0.0;
    let mut weight = 0.0;
    let mut opportunities = 0u32;
    let mut seasons_used = Vec::new();
    let mut under_review = false;
    for (index, season) in observations.iter().enumerate() {
        let Some(signal) = select(season) else {
            continue;
        };
        let sample_weight =
            f64::from(signal.opportunities) / (f64::from(signal.opportunities) + 20.0);
        let combined_weight = recency[index] * sample_weight;
        weighted_value += signal.value * combined_weight;
        weight += combined_weight;
        opportunities = opportunities.saturating_add(signal.opportunities);
        seasons_used.push(season.season);
        under_review |= signal.evidence_label == EvidenceLabel::UnderReview;
    }
    let calibrated_value = if weight == 0.0 {
        0.0
    } else {
        weighted_value / weight
    };
    let evidence_label = if seasons_used.is_empty() {
        EvidenceLabel::NoRead
    } else if under_review {
        EvidenceLabel::UnderReview
    } else {
        EvidenceLabel::Estimated
    };
    let effective_value =
        calibrated_value * f64::from(opportunities) / (f64::from(opportunities) + 20.0);
    BehaviorTraitCalibrationRow {
        trait_key: key.to_owned(),
        seasons_used,
        calibrated_value,
        effective_value,
        opportunities,
        evidence_label,
    }
}

fn season_signals(row: &TeamBehaviorSeasonObservation) -> [Option<&BehaviorSignalObservation>; 12] {
    [
        row.rookie_opportunity.as_ref(),
        row.veteran_preference.as_ref(),
        row.waiver_asset_protection.as_ref(),
        row.trade_aggression.as_ref(),
        row.deadline_buying_bias.as_ref(),
        row.matchup_intensity.as_ref(),
        row.tactical_adaptability.as_ref(),
        row.lineup_patience.as_ref(),
        row.position_flexibility.as_ref(),
        row.physical_fourth_line_preference.as_ref(),
        row.four_line_usage.as_ref(),
        row.fatigue_rotation.as_ref(),
    ]
}

pub const TEAM_BEHAVIOR_LEAGUE_EVIDENCE_SCHEMA: &str = "team_behavior_league_evidence.v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BehaviorEvidenceSourceView {
    pub source_id: String,
    pub url: String,
    pub seasons: Vec<u32>,
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorSeasonEvidenceView {
    pub team: String,
    pub season: u32,
    pub skaters: u32,
    pub player_games: u32,
    pub facts: TeamBehaviorSeasonFactsInput,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamBehaviorLeagueEvidenceView {
    pub schema: String,
    pub target_season: u32,
    pub window_seasons: u8,
    pub generated_at: String,
    pub sources: Vec<BehaviorEvidenceSourceView>,
    pub season_evidence: Vec<TeamBehaviorSeasonEvidenceView>,
    pub calibrations: Vec<TeamBehaviorCalibrationView>,
    pub rankings: TeamBehaviorRankingView,
    pub disclosures: Vec<String>,
}
