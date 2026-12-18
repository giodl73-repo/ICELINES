use serde::{Deserialize, Serialize};

use crate::view_model::context::{
    Completeness, EmptyKind, EmptyState, RecoveryAction, RecoveryActionKind, SourceKind,
    SourceState, ViewContext, ViewWarning, WarningKind,
};
use crate::view_model::scores::ScheduledGameInput;

use icelines_query_contract::schedule::pretty_season;
pub use icelines_query_contract::schedule::{ScheduleGameRow, ScheduleView, TeamChipView};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleTeamView {
    pub context: ViewContext,
    pub season: String,
    pub season_pretty: String,
    pub team: String,
    pub record: ScheduleRecord,
    pub rows: Vec<ScheduleGameRow>,
    pub total: usize,
    pub warnings: Vec<ViewWarning>,
    pub empty_state: Option<EmptyState>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamSeasonView {
    pub context: ViewContext,
    pub season: String,
    pub season_pretty: String,
    pub team: String,
    pub headline: TeamSeasonHeadline,
    pub standings: Option<TeamStandingsContext>,
    pub splits: TeamSeasonSplits,
    pub schedule_strength: TeamScheduleStrength,
    pub quality_ledger: TeamQualityLedger,
    pub form: TeamRecentForm,
    pub remaining: TeamRemainingSchedule,
    pub rows: Vec<TeamSeasonGameRow>,
    pub warnings: Vec<ViewWarning>,
    pub empty_state: Option<EmptyState>,
}

impl TeamSeasonView {
    pub fn from_games(
        context: ViewContext,
        season: String,
        team: String,
        games: Vec<ScheduledGameInput>,
    ) -> Self {
        Self::from_games_and_standings(context, season, team, games, Vec::new())
    }

    pub fn from_games_and_standings(
        mut context: ViewContext,
        season: String,
        team: String,
        games: Vec<ScheduledGameInput>,
        standings: Vec<TeamStandingInput>,
    ) -> Self {
        context
            .source_state
            .push(SourceState::complete(SourceKind::Schedule));

        let team_upper = team.trim().to_ascii_uppercase();
        let standings_context = team_standings_context(&team_upper, &standings);
        if standings_context.is_some() {
            context
                .source_state
                .push(SourceState::complete(SourceKind::Standings));
        } else {
            context
                .source_state
                .push(SourceState::missing(SourceKind::Standings));
            context.completeness = Completeness::Partial;
        }

        let mut schedule_rows: Vec<ScheduleGameRow> = games
            .into_iter()
            .map(|game| ScheduleGameRow::from_game(game, &team_upper))
            .filter(|row| row.involves(&team_upper))
            .collect();
        schedule_rows.sort_by(|a, b| a.date.cmp(&b.date));

        let final_rows: Vec<&ScheduleGameRow> = schedule_rows
            .iter()
            .filter(|row| !row.is_preseason() && row.is_final())
            .collect();
        let remaining_rows: Vec<&ScheduleGameRow> = schedule_rows
            .iter()
            .filter(|row| !row.is_preseason() && !row.is_final())
            .collect();

        let record = ScheduleRecord::for_team(&team_upper, &schedule_rows);
        let points = record.wins * 2 + record.overtime_losses;
        let max_points = record.played * 2;
        let points_percentage = if max_points > 0 {
            points as f32 / max_points as f32
        } else {
            0.0
        };
        let (goals_for, goals_against) = goals_for_against(&team_upper, final_rows.iter().copied());

        let rows: Vec<TeamSeasonGameRow> = schedule_rows
            .iter()
            .map(|row| team_season_game_row(&team_upper, row))
            .collect();
        let schedule_strength = schedule_strength(&team_upper, &schedule_rows, &standings);
        let quality_ledger = quality_ledger(&team_upper, &schedule_rows, &standings);
        let warnings = if standings_context.is_some() {
            Vec::new()
        } else {
            vec![ViewWarning {
                kind: WarningKind::MissingSource,
                source: Some(SourceKind::Standings),
                message: "Standings source not loaded; playoff distance and strength-of-schedule are unavailable in this schedule-derived view.".to_string(),
                recovery: vec![RecoveryAction {
                    label: "Fetch standings when Presidents Trophy PT.3 lands".to_string(),
                    action: RecoveryActionKind::RefreshSource {
                        source: SourceKind::Standings,
                    },
                }],
            }]
        };
        let empty_state = if rows.is_empty() {
            Some(EmptyState {
                kind: EmptyKind::NoRows,
                title: "No team season games".to_string(),
                detail: Some("No games matched the selected team season.".to_string()),
                recovery: Vec::new(),
            })
        } else {
            None
        };

        Self {
            context,
            season_pretty: pretty_season(&season),
            season,
            team: team_upper.clone(),
            headline: TeamSeasonHeadline {
                record,
                points,
                points_percentage,
                goals_for,
                goals_against,
                goal_differential: goals_for - goals_against,
            },
            standings: standings_context,
            splits: TeamSeasonSplits {
                home: split_for(&team_upper, &schedule_rows, TeamSeasonVenue::Home),
                away: split_for(&team_upper, &schedule_rows, TeamSeasonVenue::Away),
                one_goal: one_goal_split(&team_upper, &schedule_rows),
            },
            schedule_strength,
            quality_ledger,
            form: recent_form(&team_upper, &schedule_rows),
            remaining: TeamRemainingSchedule {
                games: remaining_rows.len() as u32,
                home: remaining_rows
                    .iter()
                    .filter(|row| !row.team_is_away(&team_upper))
                    .count() as u32,
                away: remaining_rows
                    .iter()
                    .filter(|row| row.team_is_away(&team_upper))
                    .count() as u32,
                next_opponents: remaining_rows
                    .iter()
                    .take(5)
                    .filter_map(|row| row.opponent_abbrev_for(&team_upper).map(str::to_owned))
                    .collect(),
            },
            rows,
            warnings,
            empty_state,
        }
    }
}

pub use icelines_source_contract::standings::TeamStandingInput;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamStandingsContext {
    pub conference: Option<String>,
    pub division: Option<String>,
    pub league_rank: Option<u32>,
    pub conference_rank: Option<u32>,
    pub division_rank: Option<u32>,
    pub wild_card_rank: Option<u32>,
    pub record: ScheduleRecord,
    pub games_played: u32,
    pub points: u32,
    pub points_percentage: f32,
    pub regulation_wins: Option<u32>,
    pub goal_differential: i32,
    pub playoff_cut_points: Option<u32>,
    pub points_above_cutline: Option<i32>,
    pub points_behind_cutline: Option<i32>,
    pub playoff_position_label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamScheduleStrength {
    pub basis: String,
    pub tier_basis: String,
    pub faced_games: u32,
    pub remaining_games: u32,
    pub faced_average_points_percentage: Option<f32>,
    pub remaining_average_points_percentage: Option<f32>,
    pub faced: OpponentTierBreakdown,
    pub remaining: OpponentTierBreakdown,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpponentTierBreakdown {
    pub top: u32,
    pub middle: u32,
    pub bottom: u32,
    pub unknown: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamQualityLedger {
    pub basis: String,
    pub quality_wins: u32,
    pub expected_wins: u32,
    pub bad_losses: u32,
    pub missed_points: u32,
    pub top_opponent_games: u32,
    pub bottom_opponent_games: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TeamSeasonHeadline {
    pub record: ScheduleRecord,
    pub points: u32,
    pub points_percentage: f32,
    pub goals_for: i32,
    pub goals_against: i32,
    pub goal_differential: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamSeasonSplits {
    pub home: TeamSeasonSplit,
    pub away: TeamSeasonSplit,
    pub one_goal: TeamSeasonSplit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeamSeasonVenue {
    Home,
    Away,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamSeasonSplit {
    pub record: ScheduleRecord,
    pub goals_for: i32,
    pub goals_against: i32,
    pub goal_differential: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamRecentForm {
    pub last_5: ScheduleRecord,
    pub last_10: ScheduleRecord,
    pub last_10_goal_differential: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamRemainingSchedule {
    pub games: u32,
    pub home: u32,
    pub away: u32,
    pub next_opponents: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamSeasonGameRow {
    pub game_id: u64,
    pub date: String,
    pub venue: TeamSeasonVenue,
    pub opponent_abbrev: String,
    pub result: String,
    pub team_score: Option<u8>,
    pub opponent_score: Option<u8>,
    pub goal_differential: Option<i16>,
    pub state_label: String,
    pub is_playoff: bool,
}

impl ScheduleTeamView {
    pub fn from_games(
        mut context: ViewContext,
        season: String,
        team: String,
        games: Vec<ScheduledGameInput>,
    ) -> Self {
        context
            .source_state
            .push(SourceState::complete(SourceKind::Schedule));

        let team_upper = team.trim().to_ascii_uppercase();
        let mut rows: Vec<ScheduleGameRow> = games
            .into_iter()
            .map(|game| ScheduleGameRow::from_game(game, &team_upper))
            .filter(|row| row.involves(&team_upper))
            .collect();
        rows.sort_by(|a, b| a.date.cmp(&b.date));

        let record = ScheduleRecord::for_team(&team_upper, &rows);
        let total = rows.len();
        let empty_state = if rows.is_empty() {
            Some(EmptyState {
                kind: EmptyKind::NoRows,
                title: "No team schedule games".to_string(),
                detail: Some("No games matched the selected team schedule.".to_string()),
                recovery: Vec::new(),
            })
        } else {
            None
        };

        Self {
            context,
            season_pretty: pretty_season(&season),
            season,
            team: team_upper,
            record,
            rows,
            total,
            warnings: Vec::new(),
            empty_state,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleMatchupView {
    pub context: ViewContext,
    pub season: String,
    pub season_pretty: String,
    pub team: String,
    pub opponent: String,
    pub regular_record: ScheduleMatchupRecord,
    pub playoff_record: ScheduleMatchupRecord,
    pub regular_rows: Vec<ScheduleGameRow>,
    pub playoff_rows: Vec<ScheduleGameRow>,
    pub rows: Vec<ScheduleGameRow>,
    pub total: usize,
    pub warnings: Vec<ViewWarning>,
    pub empty_state: Option<EmptyState>,
}

impl ScheduleMatchupView {
    pub fn from_games(
        mut context: ViewContext,
        season: String,
        team: String,
        opponent: String,
        games: Vec<ScheduledGameInput>,
    ) -> Self {
        context
            .source_state
            .push(SourceState::complete(SourceKind::Schedule));

        let team_upper = team.trim().to_ascii_uppercase();
        let opponent_upper = opponent.trim().to_ascii_uppercase();
        let mut rows: Vec<ScheduleGameRow> = games
            .into_iter()
            .map(|game| ScheduleGameRow::from_game(game, &team_upper))
            .filter(|row| row.involves(&team_upper) && row.involves(&opponent_upper))
            .collect();
        rows.sort_by(|a, b| a.date.cmp(&b.date));

        let regular_rows: Vec<ScheduleGameRow> = rows
            .iter()
            .filter(|row| !row.is_playoff())
            .cloned()
            .collect();
        let playoff_rows: Vec<ScheduleGameRow> = rows
            .iter()
            .filter(|row| row.is_playoff())
            .cloned()
            .collect();
        let regular_record =
            ScheduleMatchupRecord::for_team(&team_upper, &opponent_upper, &regular_rows);
        let playoff_record =
            ScheduleMatchupRecord::for_team(&team_upper, &opponent_upper, &playoff_rows);
        let total = rows.len();
        let empty_state = if rows.is_empty() {
            Some(EmptyState {
                kind: EmptyKind::NoRows,
                title: "No matchup games".to_string(),
                detail: Some("No games matched the selected season matchup.".to_string()),
                recovery: Vec::new(),
            })
        } else {
            None
        };

        Self {
            context,
            season_pretty: pretty_season(&season),
            season,
            team: team_upper,
            opponent: opponent_upper,
            regular_record,
            playoff_record,
            regular_rows,
            playoff_rows,
            rows,
            total,
            warnings: Vec::new(),
            empty_state,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleRecord {
    pub wins: u32,
    pub losses: u32,
    pub overtime_losses: u32,
    pub played: u32,
}

impl ScheduleRecord {
    fn for_team(team: &str, rows: &[ScheduleGameRow]) -> Self {
        let mut record = Self::default();
        for row in rows
            .iter()
            .filter(|row| !row.is_preseason() && row.is_final())
        {
            let Some(team_score) = row.team_score(team) else {
                continue;
            };
            let Some(opponent_score) = row.opponent_score(team) else {
                continue;
            };
            if team_score > opponent_score {
                record.wins += 1;
            } else if row.is_ot_or_so() {
                record.overtime_losses += 1;
            } else {
                record.losses += 1;
            }
        }
        record.played = record.wins + record.losses + record.overtime_losses;
        record
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduleMatchupRecord {
    pub team: String,
    pub opponent: String,
    pub wins: u32,
    pub losses: u32,
}

impl ScheduleMatchupRecord {
    fn for_team(team: &str, opponent: &str, rows: &[ScheduleGameRow]) -> Self {
        let mut record = Self {
            team: team.to_string(),
            opponent: opponent.to_string(),
            wins: 0,
            losses: 0,
        };
        for row in rows.iter().filter(|row| row.is_final()) {
            let Some(team_score) = row.team_score(team) else {
                continue;
            };
            let Some(opponent_score) = row.opponent_score(team) else {
                continue;
            };
            if team_score > opponent_score {
                record.wins += 1;
            } else {
                record.losses += 1;
            }
        }
        record
    }
}

fn goals_for_against<'a>(
    team: &str,
    rows: impl IntoIterator<Item = &'a ScheduleGameRow>,
) -> (i32, i32) {
    let mut goals_for = 0;
    let mut goals_against = 0;
    for row in rows {
        if let (Some(team_score), Some(opponent_score)) =
            (row.team_score(team), row.opponent_score(team))
        {
            goals_for += i32::from(team_score);
            goals_against += i32::from(opponent_score);
        }
    }
    (goals_for, goals_against)
}

fn split_for(team: &str, rows: &[ScheduleGameRow], venue: TeamSeasonVenue) -> TeamSeasonSplit {
    let venue_rows: Vec<ScheduleGameRow> = rows
        .iter()
        .filter(|row| {
            row.is_final()
                && !row.is_preseason()
                && match venue {
                    TeamSeasonVenue::Home => !row.team_is_away(team),
                    TeamSeasonVenue::Away => row.team_is_away(team),
                }
        })
        .cloned()
        .collect();
    let record = ScheduleRecord::for_team(team, &venue_rows);
    let (goals_for, goals_against) = goals_for_against(team, venue_rows.iter());
    TeamSeasonSplit {
        record,
        goals_for,
        goals_against,
        goal_differential: goals_for - goals_against,
    }
}

fn one_goal_split(team: &str, rows: &[ScheduleGameRow]) -> TeamSeasonSplit {
    let one_goal_rows: Vec<ScheduleGameRow> = rows
        .iter()
        .filter(|row| {
            row.is_final()
                && !row.is_preseason()
                && matches!(
                    (row.team_score(team), row.opponent_score(team)),
                    (Some(team_score), Some(opponent_score))
                        if team_score.abs_diff(opponent_score) == 1
                )
        })
        .cloned()
        .collect();
    let record = ScheduleRecord::for_team(team, &one_goal_rows);
    let (goals_for, goals_against) = goals_for_against(team, one_goal_rows.iter());
    TeamSeasonSplit {
        record,
        goals_for,
        goals_against,
        goal_differential: goals_for - goals_against,
    }
}

fn schedule_strength(
    team: &str,
    rows: &[ScheduleGameRow],
    standings: &[TeamStandingInput],
) -> TeamScheduleStrength {
    let mut faced = OpponentTierBreakdown::default();
    let mut remaining = OpponentTierBreakdown::default();
    let mut faced_pct_sum = 0.0_f32;
    let mut faced_pct_count = 0_u32;
    let mut remaining_pct_sum = 0.0_f32;
    let mut remaining_pct_count = 0_u32;

    for row in rows.iter().filter(|row| !row.is_preseason()) {
        let opponent = row.opponent_abbrev_for(team).unwrap_or_default();
        let tier = opponent_tier(opponent, standings);
        if row.is_final() {
            faced.add(tier);
            if let Some(pct) = opponent_points_percentage(opponent, standings) {
                faced_pct_sum += pct;
                faced_pct_count += 1;
            }
        } else {
            remaining.add(tier);
            if let Some(pct) = opponent_points_percentage(opponent, standings) {
                remaining_pct_sum += pct;
                remaining_pct_count += 1;
            }
        }
    }

    TeamScheduleStrength {
        basis: "current standings points percentage".to_string(),
        tier_basis: "top/middle/bottom thirds by current standings points percentage".to_string(),
        faced_games: faced.total(),
        remaining_games: remaining.total(),
        faced_average_points_percentage: average(faced_pct_sum, faced_pct_count),
        remaining_average_points_percentage: average(remaining_pct_sum, remaining_pct_count),
        faced,
        remaining,
    }
}

fn quality_ledger(
    team: &str,
    rows: &[ScheduleGameRow],
    standings: &[TeamStandingInput],
) -> TeamQualityLedger {
    let mut ledger = TeamQualityLedger {
        basis: "quality win = final win over top-third opponent; expected win = final win over bottom-third opponent; bad loss = final loss/OTL to bottom-third opponent".to_string(),
        quality_wins: 0,
        expected_wins: 0,
        bad_losses: 0,
        missed_points: 0,
        top_opponent_games: 0,
        bottom_opponent_games: 0,
    };

    for row in rows
        .iter()
        .filter(|row| row.is_final() && !row.is_preseason())
    {
        let opponent = row.opponent_abbrev_for(team).unwrap_or_default();
        let tier = opponent_tier(opponent, standings);
        if tier == OpponentTier::Top {
            ledger.top_opponent_games += 1;
        } else if tier == OpponentTier::Bottom {
            ledger.bottom_opponent_games += 1;
        }

        let Some(team_score) = row.team_score(team) else {
            continue;
        };
        let Some(opponent_score) = row.opponent_score(team) else {
            continue;
        };
        if team_score > opponent_score && tier == OpponentTier::Top {
            ledger.quality_wins += 1;
        }
        if team_score > opponent_score && tier == OpponentTier::Bottom {
            ledger.expected_wins += 1;
        }
        if team_score < opponent_score && tier == OpponentTier::Bottom {
            ledger.bad_losses += 1;
            ledger.missed_points += if row.is_ot_or_so() { 1 } else { 2 };
        }
    }

    ledger
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpponentTier {
    Top,
    Middle,
    Bottom,
    Unknown,
}

impl OpponentTierBreakdown {
    fn add(&mut self, tier: OpponentTier) {
        match tier {
            OpponentTier::Top => self.top += 1,
            OpponentTier::Middle => self.middle += 1,
            OpponentTier::Bottom => self.bottom += 1,
            OpponentTier::Unknown => self.unknown += 1,
        }
    }

    fn total(&self) -> u32 {
        self.top + self.middle + self.bottom + self.unknown
    }
}

fn opponent_tier(opponent: &str, standings: &[TeamStandingInput]) -> OpponentTier {
    let mut ranked: Vec<&TeamStandingInput> = standings.iter().collect();
    if ranked.is_empty() {
        return OpponentTier::Unknown;
    }
    ranked.sort_by(|a, b| {
        b.points_percentage
            .partial_cmp(&a.points_percentage)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.points.cmp(&a.points))
            .then_with(|| a.team.cmp(&b.team))
    });
    let Some(index) = ranked
        .iter()
        .position(|row| row.team.eq_ignore_ascii_case(opponent))
    else {
        return OpponentTier::Unknown;
    };
    let top_cut = ranked.len().div_ceil(3);
    let bottom_cut = ranked.len() - ranked.len() / 3;
    if index < top_cut {
        OpponentTier::Top
    } else if index >= bottom_cut {
        OpponentTier::Bottom
    } else {
        OpponentTier::Middle
    }
}

fn opponent_points_percentage(opponent: &str, standings: &[TeamStandingInput]) -> Option<f32> {
    standings
        .iter()
        .find(|row| row.team.eq_ignore_ascii_case(opponent))
        .map(|row| row.points_percentage)
}

fn average(sum: f32, count: u32) -> Option<f32> {
    if count == 0 {
        None
    } else {
        Some(sum / count as f32)
    }
}

fn team_standings_context(
    team: &str,
    standings: &[TeamStandingInput],
) -> Option<TeamStandingsContext> {
    let row = standings
        .iter()
        .find(|row| row.team.eq_ignore_ascii_case(team))?;
    let playoff_cut_points = row
        .conference
        .as_deref()
        .and_then(|conference| conference_playoff_cut_points(conference, standings));
    let points_delta = playoff_cut_points.map(|cut| row.points as i32 - cut as i32);
    let playoff_position_label = if let Some(rank) = row.division_rank {
        if rank <= 3 {
            format!("division {}", rank)
        } else if let Some(wild_card_rank) = row.wild_card_rank {
            format!("wild card {}", wild_card_rank)
        } else if let Some(conference_rank) = row.conference_rank {
            format!("conference {}", conference_rank)
        } else {
            "outside top three division".to_string()
        }
    } else if let Some(wild_card_rank) = row.wild_card_rank {
        format!("wild card {}", wild_card_rank)
    } else if let Some(conference_rank) = row.conference_rank {
        format!("conference {}", conference_rank)
    } else {
        "unknown".to_string()
    };

    Some(TeamStandingsContext {
        conference: row.conference.clone(),
        division: row.division.clone(),
        league_rank: row.league_rank,
        conference_rank: row.conference_rank,
        division_rank: row.division_rank,
        wild_card_rank: row.wild_card_rank,
        record: ScheduleRecord {
            wins: row.wins,
            losses: row.losses,
            overtime_losses: row.overtime_losses,
            played: row.games_played,
        },
        games_played: row.games_played,
        points: row.points,
        points_percentage: row.points_percentage,
        regulation_wins: row.regulation_wins,
        goal_differential: row.goal_differential,
        playoff_cut_points,
        points_above_cutline: points_delta.filter(|delta| *delta >= 0),
        points_behind_cutline: points_delta.filter(|delta| *delta < 0).map(i32::abs),
        playoff_position_label,
    })
}

fn conference_playoff_cut_points(conference: &str, standings: &[TeamStandingInput]) -> Option<u32> {
    let mut conference_rows: Vec<&TeamStandingInput> = standings
        .iter()
        .filter(|row| row.conference.as_deref() == Some(conference))
        .collect();
    conference_rows.sort_by(|a, b| {
        a.conference_rank
            .unwrap_or(u32::MAX)
            .cmp(&b.conference_rank.unwrap_or(u32::MAX))
            .then_with(|| b.points.cmp(&a.points))
            .then_with(|| a.team.cmp(&b.team))
    });
    conference_rows.get(7).map(|row| row.points)
}

fn recent_form(team: &str, rows: &[ScheduleGameRow]) -> TeamRecentForm {
    let finals: Vec<ScheduleGameRow> = rows
        .iter()
        .filter(|row| row.is_final() && !row.is_preseason())
        .cloned()
        .collect();
    let last_5: Vec<ScheduleGameRow> = finals.iter().rev().take(5).cloned().collect();
    let last_10: Vec<ScheduleGameRow> = finals.iter().rev().take(10).cloned().collect();
    let (last_10_for, last_10_against) = goals_for_against(team, last_10.iter());
    TeamRecentForm {
        last_5: ScheduleRecord::for_team(team, &last_5),
        last_10: ScheduleRecord::for_team(team, &last_10),
        last_10_goal_differential: last_10_for - last_10_against,
    }
}

fn team_season_game_row(team: &str, row: &ScheduleGameRow) -> TeamSeasonGameRow {
    let team_score = row.team_score(team);
    let opponent_score = row.opponent_score(team);
    let result = if row.is_final() {
        match (team_score, opponent_score) {
            (Some(team_score), Some(opponent_score)) if team_score > opponent_score => "W",
            (Some(_), Some(_)) if row.is_ot_or_so() => "OTL",
            (Some(_), Some(_)) => "L",
            _ => "",
        }
    } else if row.is_live() {
        "LIVE"
    } else {
        "SCHEDULED"
    }
    .to_string();
    TeamSeasonGameRow {
        game_id: row.game_id,
        date: row.date.clone(),
        venue: if row.team_is_away(team) {
            TeamSeasonVenue::Away
        } else {
            TeamSeasonVenue::Home
        },
        opponent_abbrev: row.opponent_abbrev_for(team).unwrap_or("").to_string(),
        result,
        team_score,
        opponent_score,
        goal_differential: match (team_score, opponent_score) {
            (Some(team_score), Some(opponent_score)) => {
                Some(i16::from(team_score) - i16::from(opponent_score))
            }
            _ => None,
        },
        state_label: row.state_label.clone(),
        is_playoff: row.is_playoff,
    }
}
