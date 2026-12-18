//! Renderer-neutral GM, manager, and opponent-specific deployment behavior.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::team_lineup::{TeamLineupPlayerView, TeamLineupProjectionView};
use super::EvidenceLabel;
use icelines_domain_kit::teams::is_uppercase_team_abbreviation as valid_team;

pub use icelines_query_contract::management_behavior::*;

pub const BENCH_GAME_PLAN_SCHEMA: &str = "bench_game_plan.v1";
pub const SCHEDULE_REST_PROFILE_SCHEMA: &str = "schedule_rest_profile.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpponentTacticalStyle {
    NorthSouthRush,
    EastWestPossession,
    DumpAndChase,
    HeavyCycle,
    Counterattack,
    Balanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BenchTacticalResponse {
    NeutralZoneContain,
    LayeredDisruption,
    QuickSupportExit,
    LowZoneSupport,
    PuckSecurity,
    Balanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BenchForwardRole {
    PrimaryScoring,
    SecondaryScoring,
    Matchup,
    CheckingEnergy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerMatchupRoleInput {
    pub player_id: u32,
    /// Each score is 0 through 100 and must retain its own upstream evidence.
    pub defensive_score: f64,
    pub transition_score: f64,
    pub forecheck_score: f64,
    pub physical_score: f64,
    pub evidence_games: u32,
    pub evidence_label: EvidenceLabel,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BenchScheduleLoad {
    pub is_home: bool,
    pub back_to_back: bool,
    pub third_game_in_four_nights: bool,
    pub travel_km: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchGamePlanInput {
    pub opponent: String,
    pub opponent_style: OpponentTacticalStyle,
    #[serde(default)]
    pub opponent_primary_threat: Option<String>,
    pub schedule_load: BenchScheduleLoad,
    #[serde(default)]
    pub opponent_schedule_load: Option<BenchScheduleLoad>,
    pub player_roles: Vec<PlayerMatchupRoleInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchForwardAssignmentView {
    pub line: u8,
    pub role: BenchForwardRole,
    pub player_ids: Vec<u32>,
    pub suitability_score: f64,
    pub projected_five_on_five_share_pct: f64,
    pub target: Option<String>,
    pub evidence_label: EvidenceLabel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchDefenseAssignmentView {
    pub pair: u8,
    pub primary_matchup: bool,
    pub player_ids: Vec<u32>,
    pub suitability_score: f64,
    pub target: Option<String>,
    pub evidence_label: EvidenceLabel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchGamePlanView {
    pub schema: String,
    pub team: String,
    pub opponent: String,
    pub opponent_style: OpponentTacticalStyle,
    pub tactical_response: BenchTacticalResponse,
    pub manager_profile_id: String,
    pub hard_match_confidence: f64,
    /// Signed 0-100 team-strength adjustment from opponent-specific lineup
    /// suitability and estimated plan execution. Schedule fatigue is excluded
    /// here because IceCast already models it from the schedule.
    #[serde(default)]
    pub tactical_matchup_edge: f64,
    /// Signed 0-100 team-strength adjustment from relative schedule fatigue.
    pub schedule_fatigue_edge: f64,
    pub forward_assignments: Vec<BenchForwardAssignmentView>,
    pub defense_assignments: Vec<BenchDefenseAssignmentView>,
    pub warnings: Vec<String>,
    pub disclosures: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleRestGameInput {
    pub opponent: String,
    pub team_load: BenchScheduleLoad,
    pub opponent_load: BenchScheduleLoad,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleRestProfileView {
    pub schema: String,
    pub team: String,
    pub games: usize,
    pub own_back_to_backs: usize,
    pub opponents_on_back_to_backs: usize,
    pub own_third_in_four: usize,
    pub opponents_in_third_in_four: usize,
    pub rested_vs_tired: usize,
    pub tired_vs_rested: usize,
    pub net_back_to_back_opportunity: i32,
    pub average_schedule_fatigue_edge: f64,
    pub disclosures: Vec<String>,
}

pub fn build_schedule_rest_profile(
    team: &str,
    games: &[ScheduleRestGameInput],
) -> Result<ScheduleRestProfileView, String> {
    if !valid_team(team) {
        return Err("schedule rest profile requires an NHL team".to_owned());
    }
    for game in games {
        if !valid_team(&game.opponent) || game.opponent == team {
            return Err("schedule rest games require distinct NHL opponents".to_owned());
        }
        for load in [&game.team_load, &game.opponent_load] {
            if !load.travel_km.is_finite() || load.travel_km < 0.0 {
                return Err("schedule rest travel must be finite and non-negative".to_owned());
            }
        }
    }
    let own_back_to_backs = games
        .iter()
        .filter(|game| game.team_load.back_to_back)
        .count();
    let opponents_on_back_to_backs = games
        .iter()
        .filter(|game| game.opponent_load.back_to_back)
        .count();
    let own_third_in_four = games
        .iter()
        .filter(|game| game.team_load.third_game_in_four_nights)
        .count();
    let opponents_in_third_in_four = games
        .iter()
        .filter(|game| game.opponent_load.third_game_in_four_nights)
        .count();
    let rested_vs_tired = games
        .iter()
        .filter(|game| !game.team_load.back_to_back && game.opponent_load.back_to_back)
        .count();
    let tired_vs_rested = games
        .iter()
        .filter(|game| game.team_load.back_to_back && !game.opponent_load.back_to_back)
        .count();
    let average_schedule_fatigue_edge = if games.is_empty() {
        0.0
    } else {
        games
            .iter()
            .map(|game| {
                ((schedule_fatigue_load(&game.opponent_load)
                    - schedule_fatigue_load(&game.team_load))
                    * 1.25)
                    .clamp(-3.0, 3.0)
            })
            .sum::<f64>()
            / games.len() as f64
    };
    Ok(ScheduleRestProfileView {
        schema: SCHEDULE_REST_PROFILE_SCHEMA.to_owned(),
        team: team.to_owned(),
        games: games.len(),
        own_back_to_backs,
        opponents_on_back_to_backs,
        own_third_in_four,
        opponents_in_third_in_four,
        rested_vs_tired,
        tired_vs_rested,
        net_back_to_back_opportunity: opponents_on_back_to_backs as i32
            - own_back_to_backs as i32,
        average_schedule_fatigue_edge,
        disclosures: vec![
            "Rest opportunity is schedule context, not team talent.".to_owned(),
            "Opponent back-to-back counts and own back-to-back counts are reported separately; the net is not a causal wins estimate.".to_owned(),
        ],
    })
}

pub fn build_bench_game_plan(
    lineup: &TeamLineupProjectionView,
    profile: &TeamDecisionProfile,
    input: &BenchGamePlanInput,
) -> Result<BenchGamePlanView, String> {
    profile.validate()?;
    if !profile.team.eq_ignore_ascii_case(&lineup.team) || profile.season != lineup.roster_season {
        return Err("manager profile and lineup identify different team seasons".to_owned());
    }
    if !valid_team(&input.opponent) || input.opponent.eq_ignore_ascii_case(&lineup.team) {
        return Err("Bench game plan requires a distinct NHL opponent".to_owned());
    }
    if !input.schedule_load.travel_km.is_finite() || input.schedule_load.travel_km < 0.0 {
        return Err("Bench game-plan travel must be finite and non-negative".to_owned());
    }
    let lineup_ids = lineup_player_ids(lineup);
    let mut roles = BTreeMap::new();
    for role in &input.player_roles {
        if !lineup_ids.contains(&role.player_id) || roles.insert(role.player_id, role).is_some() {
            return Err("matchup role evidence must uniquely reference lineup players".to_owned());
        }
        for score in [
            role.defensive_score,
            role.transition_score,
            role.forecheck_score,
            role.physical_score,
        ] {
            if !score.is_finite() || !(0.0..=100.0).contains(&score) {
                return Err("matchup role scores must be between 0 and 100".to_owned());
            }
        }
    }

    let mut warnings = Vec::new();
    if roles.len() < lineup_ids.len().saturating_sub(2) {
        warnings.push(
            "Matchup-role evidence is incomplete; missing players remain neutral at 50.".to_owned(),
        );
    }
    let response = tactical_response(input.opponent_style);
    let target = input.opponent_primary_threat.clone();
    let mut line_rows = lineup
        .forward_lines
        .iter()
        .map(|line| {
            let players = [&line.left_wing, &line.center, &line.right_wing]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            UnitScores::from_players(&players, &roles, input.opponent_style)
                .map(|scores| (line.line, players, scores))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "Bench game plan requires four complete forward lines".to_owned())?;
    let matchup_line = best_unit(&line_rows, |scores| scores.matchup);
    let checking_line = best_unit_excluding(&line_rows, matchup_line, |scores| scores.checking);
    let remaining = line_rows
        .iter()
        .filter(|(line, _, _)| *line != matchup_line && *line != checking_line)
        .map(|(line, _, scores)| (*line, scores.offense))
        .collect::<Vec<_>>();
    let primary_scoring = remaining
        .iter()
        .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
        .map(|row| row.0)
        .unwrap_or(matchup_line);

    let shares = projected_line_shares(profile, &input.schedule_load, checking_line);
    let mut forward_assignments = line_rows
        .drain(..)
        .map(|(line, players, scores)| {
            let role = if line == matchup_line {
                BenchForwardRole::Matchup
            } else if line == checking_line {
                BenchForwardRole::CheckingEnergy
            } else if line == primary_scoring {
                BenchForwardRole::PrimaryScoring
            } else {
                BenchForwardRole::SecondaryScoring
            };
            let suitability_score = match role {
                BenchForwardRole::Matchup => scores.matchup,
                BenchForwardRole::CheckingEnergy => scores.checking,
                BenchForwardRole::PrimaryScoring | BenchForwardRole::SecondaryScoring => {
                    scores.offense
                }
            };
            BenchForwardAssignmentView {
                line,
                role,
                player_ids: players.iter().map(|player| player.player_id).collect(),
                suitability_score,
                projected_five_on_five_share_pct: shares[usize::from(line - 1)],
                target: matches!(role, BenchForwardRole::Matchup)
                    .then(|| target.clone())
                    .flatten(),
                evidence_label: EvidenceLabel::Estimated,
            }
        })
        .collect::<Vec<_>>();
    forward_assignments.sort_by_key(|row| row.line);

    let pair_rows = lineup
        .defense_pairs
        .iter()
        .map(|pair| {
            let players = [&pair.left, &pair.right]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            UnitScores::from_players(&players, &roles, input.opponent_style)
                .map(|scores| (pair.pair, players, scores))
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| "Bench game plan requires three complete defense pairs".to_owned())?;
    let matchup_pair = best_unit(&pair_rows, |scores| scores.matchup);
    let defense_assignments = pair_rows
        .into_iter()
        .map(|(pair, players, scores)| BenchDefenseAssignmentView {
            pair,
            primary_matchup: pair == matchup_pair,
            player_ids: players.iter().map(|player| player.player_id).collect(),
            suitability_score: scores.matchup,
            target: (pair == matchup_pair).then(|| target.clone()).flatten(),
            evidence_label: EvidenceLabel::Estimated,
        })
        .collect::<Vec<_>>();

    let intensity = profile.manager.matchup_intensity.effective_value();
    let adaptability = profile.manager.tactical_adaptability.effective_value();
    let home_change = if input.schedule_load.is_home {
        0.16
    } else {
        -0.08
    };
    let fatigue = schedule_fatigue_load(&input.schedule_load) * 0.10;
    let hard_match_confidence =
        (0.55 + intensity * 0.18 + adaptability * 0.10 + home_change - fatigue).clamp(0.05, 0.95);
    let opponent_fatigue = input
        .opponent_schedule_load
        .as_ref()
        .map(schedule_fatigue_load)
        .unwrap_or(0.0);
    let schedule_fatigue_edge =
        ((opponent_fatigue - schedule_fatigue_load(&input.schedule_load)) * 1.25).clamp(-3.0, 3.0);
    let matchup_forward = forward_assignments
        .iter()
        .find(|row| row.role == BenchForwardRole::Matchup)
        .map(|row| row.suitability_score)
        .unwrap_or(50.0);
    let primary_defense = defense_assignments
        .iter()
        .find(|row| row.primary_matchup)
        .map(|row| row.suitability_score)
        .unwrap_or(50.0);
    let primary_scoring = forward_assignments
        .iter()
        .find(|row| row.role == BenchForwardRole::PrimaryScoring)
        .map(|row| row.suitability_score)
        .unwrap_or(50.0);
    let plan_suitability = matchup_forward * 0.50 + primary_defense * 0.35 + primary_scoring * 0.15;
    let tactical_matchup_edge =
        (((plan_suitability - 50.0) / 50.0) * hard_match_confidence * 3.0).clamp(-3.0, 3.0);

    Ok(BenchGamePlanView {
        schema: BENCH_GAME_PLAN_SCHEMA.to_owned(),
        team: lineup.team.clone(),
        opponent: input.opponent.to_ascii_uppercase(),
        opponent_style: input.opponent_style,
        tactical_response: response,
        manager_profile_id: profile.id.clone(),
        hard_match_confidence,
        tactical_matchup_edge,
        schedule_fatigue_edge,
        forward_assignments,
        defense_assignments,
        warnings,
        disclosures: vec![
            "Assignments are opponent-specific simulated manager decisions, not confirmed lines.".to_owned(),
            "Home last change raises hard-match confidence; back-to-backs, third-in-four load, and travel reduce it.".to_owned(),
            "Relative fatigue compares both teams, so catching a tired opponent and playing tired are distinct schedule effects.".to_owned(),
            "The tactical matchup edge excludes the separate schedule-fatigue edge so IceCast can apply the game plan without counting its schedule model twice.".to_owned(),
            "A fatigue-rotation manager can roll the checking/energy line more on compressed schedules instead of automatically shortening the bench.".to_owned(),
        ],
    })
}

#[derive(Debug, Clone, Copy)]
struct UnitScores {
    offense: f64,
    matchup: f64,
    checking: f64,
}

impl UnitScores {
    fn from_players(
        players: &[&TeamLineupPlayerView],
        roles: &BTreeMap<u32, &PlayerMatchupRoleInput>,
        style: OpponentTacticalStyle,
    ) -> Option<Self> {
        if players.is_empty() {
            return None;
        }
        let mut offense = 0.0;
        let mut defense = 0.0;
        let mut transition = 0.0;
        let mut forecheck = 0.0;
        let mut physical = 0.0;
        for player in players {
            let games = f64::from(player.score.sample_games);
            offense += player.score.value.unwrap_or(50.0) * games / (games + 20.0)
                + 50.0 * 20.0 / (games + 20.0);
            if let Some(role) = roles.get(&player.player_id) {
                let confidence =
                    f64::from(role.evidence_games) / (f64::from(role.evidence_games) + 20.0);
                defense += 50.0 + (role.defensive_score - 50.0) * confidence;
                transition += 50.0 + (role.transition_score - 50.0) * confidence;
                forecheck += 50.0 + (role.forecheck_score - 50.0) * confidence;
                physical += 50.0 + (role.physical_score - 50.0) * confidence;
            } else {
                defense += 50.0;
                transition += 50.0;
                forecheck += 50.0;
                physical += 50.0;
            }
        }
        let count = players.len() as f64;
        let offense = offense / count;
        let defense = defense / count;
        let transition = transition / count;
        let forecheck = forecheck / count;
        let physical = physical / count;
        let matchup = match style {
            OpponentTacticalStyle::NorthSouthRush => {
                defense * 0.55 + transition * 0.35 + offense * 0.10
            }
            OpponentTacticalStyle::EastWestPossession => {
                defense * 0.60 + transition * 0.25 + offense * 0.15
            }
            OpponentTacticalStyle::DumpAndChase => {
                defense * 0.45 + physical * 0.30 + transition * 0.25
            }
            OpponentTacticalStyle::HeavyCycle => {
                defense * 0.45 + physical * 0.40 + forecheck * 0.15
            }
            OpponentTacticalStyle::Counterattack => {
                transition * 0.50 + defense * 0.35 + offense * 0.15
            }
            OpponentTacticalStyle::Balanced => defense * 0.45 + transition * 0.30 + offense * 0.25,
        };
        Some(Self {
            offense,
            matchup,
            checking: physical * 0.55 + forecheck * 0.35 + defense * 0.10,
        })
    }
}

fn tactical_response(style: OpponentTacticalStyle) -> BenchTacticalResponse {
    match style {
        OpponentTacticalStyle::NorthSouthRush => BenchTacticalResponse::NeutralZoneContain,
        OpponentTacticalStyle::EastWestPossession => BenchTacticalResponse::LayeredDisruption,
        OpponentTacticalStyle::DumpAndChase => BenchTacticalResponse::QuickSupportExit,
        OpponentTacticalStyle::HeavyCycle => BenchTacticalResponse::LowZoneSupport,
        OpponentTacticalStyle::Counterattack => BenchTacticalResponse::PuckSecurity,
        OpponentTacticalStyle::Balanced => BenchTacticalResponse::Balanced,
    }
}

fn projected_line_shares(
    profile: &TeamDecisionProfile,
    load: &BenchScheduleLoad,
    checking_line: u8,
) -> [f64; 4] {
    let mut shares = [31.0, 27.0, 23.0, 19.0];
    let fatigue = f64::from(load.back_to_back)
        + f64::from(load.third_game_in_four_nights) * 0.75
        + (load.travel_km / 4_000.0).min(0.75);
    let roll = (profile
        .manager
        .physical_fourth_line_preference
        .effective_value()
        * 1.5
        + (profile.manager.four_line_usage.effective_value()
            + profile.manager.fatigue_rotation.effective_value())
            * fatigue
            * 2.5)
        .clamp(-4.0, 4.0);
    let checking_index = usize::from(checking_line - 1);
    shares[checking_index] += roll;
    let debit = roll / 3.0;
    for (index, share) in shares.iter_mut().enumerate() {
        if index != checking_index {
            *share -= debit;
        }
    }
    shares
}

fn schedule_fatigue_load(load: &BenchScheduleLoad) -> f64 {
    f64::from(load.back_to_back)
        + f64::from(load.third_game_in_four_nights) * 0.75
        + (load.travel_km / 4_000.0).min(0.75)
}

fn best_unit<T>(rows: &[(u8, Vec<T>, UnitScores)], score: impl Fn(&UnitScores) -> f64) -> u8 {
    rows.iter()
        .max_by(|a, b| {
            score(&a.2)
                .total_cmp(&score(&b.2))
                .then_with(|| b.0.cmp(&a.0))
        })
        .map(|row| row.0)
        .unwrap_or(1)
}

fn best_unit_excluding<T>(
    rows: &[(u8, Vec<T>, UnitScores)],
    excluded: u8,
    score: impl Fn(&UnitScores) -> f64,
) -> u8 {
    rows.iter()
        .filter(|row| row.0 != excluded)
        .max_by(|a, b| {
            score(&a.2)
                .total_cmp(&score(&b.2))
                .then_with(|| b.0.cmp(&a.0))
        })
        .map(|row| row.0)
        .unwrap_or(excluded)
}

fn lineup_player_ids(lineup: &TeamLineupProjectionView) -> BTreeSet<u32> {
    lineup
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
        .flatten()
        .map(|player| player.player_id)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use crate::model::Position;

    use super::*;
    use crate::view_model::team_lineup::{
        build_team_lineup_projection, LineupAssignmentEvidence, TeamLineupPlayerInput,
    };
    use crate::view_model::TeamCeilingLens;

    fn tendency(value: f64) -> BehaviorTraitView {
        BehaviorTraitView {
            value,
            evidence_games: 82,
            evidence_label: EvidenceLabel::Estimated,
        }
    }

    fn profile() -> TeamDecisionProfile {
        TeamDecisionProfile {
            schema: TEAM_DECISION_PROFILE_SCHEMA.to_owned(),
            id: "nyr-manager-2026-27".to_owned(),
            team: "NYR".to_owned(),
            season: 20262027,
            general_manager: GeneralManagerBehaviorProfile {
                rookie_opportunity: tendency(0.2),
                veteran_preference: tendency(0.1),
                waiver_asset_protection: tendency(0.4),
                trade_aggression: tendency(0.3),
                deadline_buying_bias: tendency(0.2),
            },
            manager: ManagerBehaviorProfile {
                matchup_intensity: tendency(0.8),
                tactical_adaptability: tendency(0.7),
                lineup_patience: tendency(0.2),
                position_flexibility: tendency(0.5),
                physical_fourth_line_preference: tendency(0.8),
                four_line_usage: tendency(0.8),
                fatigue_rotation: tendency(0.9),
            },
            disclosures: vec!["Synthetic test profile".to_owned()],
        }
    }

    fn tenure(person_id: &str, role: LeadershipRole, started_on: &str) -> LeadershipTenureInput {
        LeadershipTenureInput {
            person_id: person_id.to_owned(),
            person_name: person_id.replace('-', " "),
            role,
            team: "NYR".to_owned(),
            started_on: started_on.to_owned(),
            ended_on: None,
            source_url: "https://example.test/appointment".to_owned(),
            source_title: "Official appointment".to_owned(),
        }
    }

    fn marker(person_id: &str, trait_key: &str, value: f64) -> BehaviorResearchMarkerInput {
        BehaviorResearchMarkerInput {
            marker_id: format!("{person_id}-{trait_key}"),
            person_id: person_id.to_owned(),
            role: LeadershipRole::HeadCoach,
            trait_key: trait_key.to_owned(),
            value,
            confidence: 0.8,
            published_on: "2024-06-01".to_owned(),
            source_url: "https://example.test/profile".to_owned(),
            source_title: "Dated coaching profile".to_owned(),
            evidence_summary: "The coach repeatedly used matchup deployment at a prior stop."
                .to_owned(),
            observed_team: Some("CBJ".to_owned()),
        }
    }

    #[test]
    fn leadership_change_retires_predecessor_markers() {
        let input = TeamBehaviorResearchInput {
            schema: TEAM_BEHAVIOR_RESEARCH_SCHEMA.to_owned(),
            team: "NYR".to_owned(),
            target_season: 20262027,
            as_of: "2026-07-23".to_owned(),
            leadership: vec![tenure("new-coach", LeadershipRole::HeadCoach, "2026-05-01")],
            markers: vec![marker("old-coach", "matchup_intensity", -1.0)],
        };
        let view = apply_team_behavior_research(&profile(), &input).unwrap();
        assert!(!view.marker_decisions[0].accepted);
        assert_eq!(view.enriched_profile.manager.matchup_intensity.value, 0.8);
    }

    #[test]
    fn active_leader_carries_dated_prior_team_markers_at_capped_weight() {
        let input = TeamBehaviorResearchInput {
            schema: TEAM_BEHAVIOR_RESEARCH_SCHEMA.to_owned(),
            team: "NYR".to_owned(),
            target_season: 20262027,
            as_of: "2026-07-23".to_owned(),
            leadership: vec![tenure(
                "current-coach",
                LeadershipRole::HeadCoach,
                "2026-05-01",
            )],
            markers: vec![marker("current-coach", "matchup_intensity", -1.0)],
        };
        let view = apply_team_behavior_research(&profile(), &input).unwrap();
        assert!(view.marker_decisions[0].accepted);
        let value = view.enriched_profile.manager.matchup_intensity.value;
        assert!(
            value < 0.8 && value > 0.35,
            "research is directional but capped: {value}"
        );
        assert_eq!(view.traits[5].marker_ids.len(), 1);
    }

    fn player(id: u32, position: Position) -> TeamLineupPlayerInput {
        TeamLineupPlayerInput {
            player_id: id,
            display_name: format!("Player {id}"),
            team: "NYR".to_owned(),
            prior_team: None,
            primary_position: position,
            eligible_positions: vec![position],
            headshot_canonical_url: None,
            games_played: 82,
            lens_scores: BTreeMap::from([(TeamCeilingLens::PointsPace, Some(70.0))]),
            score_evidence: EvidenceLabel::Estimated,
            power_play_role_score: None,
            penalty_kill_role_score: None,
            special_teams_evidence: None,
            requested_slot: None,
            assignment_evidence: LineupAssignmentEvidence::Scenario,
        }
    }

    fn lineup() -> TeamLineupProjectionView {
        let mut players = (0..12)
            .map(|index| {
                player(
                    100 + index,
                    [Position::LeftWing, Position::Center, Position::RightWing][index as usize % 3],
                )
            })
            .collect::<Vec<_>>();
        players.extend((0..6).map(|index| player(200 + index, Position::Defense)));
        players.extend((0..2).map(|index| player(300 + index, Position::Goalie)));
        build_team_lineup_projection("NYR", 20262027, players).unwrap()
    }

    fn input(load: BenchScheduleLoad) -> BenchGamePlanInput {
        let mut player_roles = Vec::new();
        for id in 100..112 {
            let matchup = (103..106).contains(&id);
            let checking = (109..112).contains(&id);
            player_roles.push(PlayerMatchupRoleInput {
                player_id: id,
                defensive_score: if matchup { 92.0 } else { 55.0 },
                transition_score: if matchup { 90.0 } else { 55.0 },
                forecheck_score: if checking { 94.0 } else { 50.0 },
                physical_score: if checking { 96.0 } else { 45.0 },
                evidence_games: 82,
                evidence_label: EvidenceLabel::Estimated,
            });
        }
        for id in 200..206 {
            player_roles.push(PlayerMatchupRoleInput {
                player_id: id,
                defensive_score: if id < 202 { 90.0 } else { 55.0 },
                transition_score: if id < 202 { 88.0 } else { 55.0 },
                forecheck_score: 50.0,
                physical_score: 60.0,
                evidence_games: 82,
                evidence_label: EvidenceLabel::Estimated,
            });
        }
        BenchGamePlanInput {
            opponent: "COL".to_owned(),
            opponent_style: OpponentTacticalStyle::NorthSouthRush,
            opponent_primary_threat: Some("MacKinnon line".to_owned()),
            schedule_load: load,
            opponent_schedule_load: Some(BenchScheduleLoad {
                is_home: false,
                back_to_back: false,
                third_game_in_four_nights: false,
                travel_km: 0.0,
            }),
            player_roles,
        }
    }

    #[test]
    fn assigns_opponent_specific_matchup_and_checking_jobs() {
        let plan = build_bench_game_plan(
            &lineup(),
            &profile(),
            &input(BenchScheduleLoad {
                is_home: true,
                back_to_back: false,
                third_game_in_four_nights: false,
                travel_km: 0.0,
            }),
        )
        .unwrap();

        assert_eq!(
            plan.tactical_response,
            BenchTacticalResponse::NeutralZoneContain
        );
        assert_eq!(plan.forward_assignments[1].role, BenchForwardRole::Matchup);
        assert_eq!(
            plan.forward_assignments[3].role,
            BenchForwardRole::CheckingEnergy
        );
        assert_eq!(
            plan.forward_assignments[1].target.as_deref(),
            Some("MacKinnon line")
        );
        assert!(plan.defense_assignments[0].primary_matchup);
        assert!(plan.tactical_matchup_edge > 0.0);
    }

    #[test]
    fn back_to_back_reduces_match_confidence_and_rolls_energy_line() {
        let rested = build_bench_game_plan(
            &lineup(),
            &profile(),
            &input(BenchScheduleLoad {
                is_home: true,
                back_to_back: false,
                third_game_in_four_nights: false,
                travel_km: 0.0,
            }),
        )
        .unwrap();
        let tired = build_bench_game_plan(
            &lineup(),
            &profile(),
            &input(BenchScheduleLoad {
                is_home: false,
                back_to_back: true,
                third_game_in_four_nights: true,
                travel_km: 1_500.0,
            }),
        )
        .unwrap();

        assert!(tired.hard_match_confidence < rested.hard_match_confidence);
        assert!(tired.tactical_matchup_edge < rested.tactical_matchup_edge);
        assert!(tired.schedule_fatigue_edge < 0.0);
        let rested_energy = rested
            .forward_assignments
            .iter()
            .find(|row| row.role == BenchForwardRole::CheckingEnergy)
            .unwrap();
        let tired_energy = tired
            .forward_assignments
            .iter()
            .find(|row| row.role == BenchForwardRole::CheckingEnergy)
            .unwrap();
        assert!(
            tired_energy.projected_five_on_five_share_pct
                > rested_energy.projected_five_on_five_share_pct
        );
    }

    #[test]
    fn rest_profile_exposes_opponent_back_to_back_schedule_imbalance() {
        let games = (0..19)
            .map(|index| ScheduleRestGameInput {
                opponent: if index % 2 == 0 { "MTL" } else { "TOR" }.to_owned(),
                team_load: BenchScheduleLoad {
                    is_home: true,
                    back_to_back: index < 6,
                    third_game_in_four_nights: false,
                    travel_km: 0.0,
                },
                opponent_load: BenchScheduleLoad {
                    is_home: false,
                    back_to_back: true,
                    third_game_in_four_nights: false,
                    travel_km: 500.0,
                },
            })
            .collect::<Vec<_>>();
        let view = build_schedule_rest_profile("NYR", &games).unwrap();

        assert_eq!(view.opponents_on_back_to_backs, 19);
        assert_eq!(view.own_back_to_backs, 6);
        assert_eq!(view.net_back_to_back_opportunity, 13);
        assert_eq!(view.rested_vs_tired, 13);
        assert!(view.average_schedule_fatigue_edge > 0.0);
    }

    fn signal(value: f64, opportunities: u32) -> Option<BehaviorSignalObservation> {
        Some(BehaviorSignalObservation {
            value,
            opportunities,
            evidence_label: EvidenceLabel::Confirmed,
        })
    }

    fn historical_season(season: u32, rookie: f64) -> TeamBehaviorSeasonObservation {
        TeamBehaviorSeasonObservation {
            season,
            rookie_opportunity: signal(rookie, 40),
            veteran_preference: signal(-rookie, 35),
            waiver_asset_protection: signal(0.2, 12),
            trade_aggression: signal(0.1, 20),
            deadline_buying_bias: signal(0.3, 8),
            matchup_intensity: signal(0.5, 70),
            tactical_adaptability: signal(0.25, 50),
            lineup_patience: signal(0.1, 60),
            position_flexibility: signal(0.2, 30),
            physical_fourth_line_preference: signal(0.6, 65),
            four_line_usage: signal(0.4, 75),
            fatigue_rotation: signal(0.7, 14),
        }
    }

    #[test]
    fn calibration_supports_one_two_or_three_season_recency_windows() {
        let observations = vec![
            historical_season(20232024, -0.8),
            historical_season(20242025, -0.2),
            historical_season(20252026, 0.8),
        ];
        let calibrate = |window_seasons| {
            calibrate_team_decision_profile(&TeamBehaviorCalibrationInput {
                team: "NYR".to_owned(),
                target_season: 20262027,
                window_seasons,
                observations: observations.clone(),
            })
            .unwrap()
        };

        let one = calibrate(1);
        let two = calibrate(2);
        let three = calibrate(3);
        assert_eq!(one.profile.general_manager.rookie_opportunity.value, 0.8);
        assert!(two.profile.general_manager.rookie_opportunity.value > 0.0);
        assert!(
            three.profile.general_manager.rookie_opportunity.value
                < two.profile.general_manager.rookie_opportunity.value
        );
        assert_eq!(
            three.traits[0].seasons_used,
            vec![20252026, 20242025, 20232024]
        );
        assert_eq!(three.profile.season, 20262027);
        assert!(three.warnings.is_empty());
    }

    #[test]
    fn calibration_keeps_missing_traits_no_read_and_rejects_leakage() {
        let mut observation = TeamBehaviorSeasonObservation {
            season: 20252026,
            rookie_opportunity: signal(0.5, 20),
            ..TeamBehaviorSeasonObservation::default()
        };
        let input = |observation| TeamBehaviorCalibrationInput {
            team: "SEA".to_owned(),
            target_season: 20262027,
            window_seasons: 1,
            observations: vec![observation],
        };
        let view = calibrate_team_decision_profile(&input(observation.clone())).unwrap();
        assert_eq!(
            view.profile.manager.matchup_intensity.evidence_label,
            EvidenceLabel::NoRead
        );
        assert!(view
            .warnings
            .iter()
            .any(|warning| warning.contains("matchup_intensity")));

        observation
            .rookie_opportunity
            .as_mut()
            .unwrap()
            .evidence_label = EvidenceLabel::Simulated;
        assert!(calibrate_team_decision_profile(&input(observation)).is_err());
    }

    #[test]
    fn count_facts_create_auditable_league_relative_behavior_signals() {
        let observation = build_team_behavior_season_observation(&TeamBehaviorSeasonFactsInput {
            season: 20252026,
            rookie_opening_roster_decisions: Some(RelativeBehaviorCountFact {
                team_successes: 6,
                team_opportunities: 10,
                league_successes: 100,
                league_opportunities: 250,
                evidence_label: EvidenceLabel::Confirmed,
            }),
            ..TeamBehaviorSeasonFactsInput::default()
        })
        .unwrap();
        let rookie = observation.rookie_opportunity.unwrap();
        assert!((rookie.value - 0.4).abs() < 1e-12);
        assert_eq!(rookie.opportunities, 10);
        assert_eq!(rookie.evidence_label, EvidenceLabel::Confirmed);
        assert!(observation.matchup_intensity.is_none());
    }

    #[test]
    fn league_ranking_orders_effective_traits_and_keeps_no_read_unranked() {
        let mut nyr = profile();
        nyr.id = "nyr-profile".to_owned();
        nyr.general_manager.rookie_opportunity = tendency(0.8);
        let mut sea = profile();
        sea.id = "sea-profile".to_owned();
        sea.team = "SEA".to_owned();
        sea.general_manager.rookie_opportunity = tendency(-0.2);
        let mut mtl = profile();
        mtl.id = "mtl-profile".to_owned();
        mtl.team = "MTL".to_owned();
        mtl.general_manager.rookie_opportunity = BehaviorTraitView {
            value: 0.0,
            evidence_games: 0,
            evidence_label: EvidenceLabel::NoRead,
        };

        let view = rank_team_decision_profiles(&[sea, mtl, nyr]).unwrap();
        let rookie_rows = view
            .rows
            .iter()
            .filter(|row| row.trait_key == "rookie_opportunity")
            .collect::<Vec<_>>();
        assert_eq!(rookie_rows[0].team, "NYR");
        assert_eq!(rookie_rows[0].rank, Some(1));
        assert_eq!(rookie_rows[0].percentile, Some(100.0));
        assert_eq!(rookie_rows[1].team, "SEA");
        assert_eq!(rookie_rows[1].rank, Some(2));
        assert_eq!(rookie_rows[2].team, "MTL");
        assert_eq!(rookie_rows[2].rank, None);
        assert_eq!(rookie_rows[2].effective_value, None);
        assert!(view
            .rows
            .iter()
            .any(|row| row.trait_key == "manager_index" && row.rank.is_some()));
        assert!(view
            .coverage
            .iter()
            .find(|row| row.team == "MTL")
            .is_some_and(|row| row.ranked_traits == 11));
    }
}
