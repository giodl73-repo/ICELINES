use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use icelines_domain_kit::name::normalize_name;

use super::fantasy_goalie_plan::{
    FantasyGoaliePlanAction, FantasyGoaliePlanView, FantasyGoalieRefreshUrgency,
    FantasyGoalieStartState,
};
use icelines_domain_kit::teams::Position;

pub const FANTASY_ASSISTANT_RULES_SCHEMA: &str = "fantasy_assistant_rules.v1";
pub const FANTASY_DAILY_LINEUP_SCHEMA: &str = "fantasy_daily_lineup.v1";
pub const FANTASY_TAKEN_IMPORT_SCHEMA: &str = "fantasy_taken_import.v1";
pub const FANTASY_DRAFT_BOARD_SCHEMA: &str = "fantasy_draft_board.v1";
pub const FANTASY_DRAFT_SIMULATION_SCHEMA: &str = "fantasy_draft_simulation.v1";
pub const FANTASY_ELIGIBILITY_IMPORT_SCHEMA: &str = "fantasy_eligibility_import.v1";
pub const FANTASY_WEEK_BUDGET_SCHEMA: &str = "fantasy_week_budget.v1";
pub const FANTASY_WEEKLY_PICKUP_SCHEMA: &str = "fantasy_weekly_pickup.v1";
pub const FANTASY_INJURY_PLAN_SCHEMA: &str = "fantasy_injury_plan.v1";
pub const FANTASY_MORNING_BRIEFING_SCHEMA: &str = "fantasy_morning_briefing.v3";
const EXCEPTIONAL_RESERVE_MIN_VALUE: f64 = 6.0;
const EXCEPTIONAL_RESERVE_MIN_STARTS: f64 = 3.0;
const DRAFT_REPLACEMENT_POOL_LIMIT: usize = 120;
const DRAFT_REPLACEMENT_WEEK_LIMIT: usize = 32;
const DRAFT_EXACT_CALENDAR_CANDIDATE_LIMIT: usize = 8;
pub const FANTASY_SLEEPER_BOARD_SCHEMA: &str = "fantasy_sleeper_board.v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasySleeperInput {
    pub player_key: String,
    pub player: String,
    pub nhl_team: String,
    pub platform_positions: Vec<Position>,
    pub current_gp: u32,
    pub current_fantasy_per_game: f64,
    pub prior_gp: u32,
    pub prior_player_existed: bool,
    pub prior_rate_available: bool,
    pub prior_fantasy_per_game: f64,
    pub current_shots_per_game: f64,
    pub prior_shots_per_game: f64,
    pub current_hits_per_game: Option<f64>,
    pub prior_hits_per_game: Option<f64>,
    pub current_blocks_per_game: Option<f64>,
    pub prior_blocks_per_game: Option<f64>,
    pub current_pp_points_per_game: f64,
    pub prior_pp_points_per_game: f64,
    /// Fraction of the team's games on quiet slates, from 0.0 through 1.0.
    pub quiet_slate_rate: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasySleeperConfidence {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasySleeperComponents {
    pub league_scoring_growth: f64,
    pub category_rate_growth: f64,
    pub power_play_growth: f64,
    pub quiet_slate_value: f64,
    pub position_flexibility: f64,
    pub newcomer_opportunity: f64,
    pub sample_risk_discount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasySleeperRow {
    pub rank: usize,
    pub player_key: String,
    pub player: String,
    pub nhl_team: String,
    pub platform_positions: Vec<Position>,
    pub current_gp: u32,
    pub current_fantasy_per_game: f64,
    pub prior_fantasy_per_game: f64,
    pub score: f64,
    pub confidence: FantasySleeperConfidence,
    pub components: FantasySleeperComponents,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasySleeperBoardView {
    pub schema: String,
    pub scoring_scheme: String,
    pub stats_season: String,
    pub baseline_season: String,
    pub rows: Vec<FantasySleeperRow>,
    pub warnings: Vec<String>,
}

pub fn build_fantasy_sleeper_board(
    scoring_scheme: impl Into<String>,
    stats_season: impl Into<String>,
    baseline_season: impl Into<String>,
    inputs: Vec<FantasySleeperInput>,
    top: usize,
) -> FantasySleeperBoardView {
    let baseline_source_gaps = inputs
        .iter()
        .filter(|input| input.prior_player_existed && !input.prior_rate_available)
        .count();
    let mut rows = inputs
        .into_iter()
        .filter(|input| input.current_gp >= 10)
        .map(score_sleeper)
        .collect::<Vec<_>>();
    rows.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| {
                b.current_fantasy_per_game
                    .total_cmp(&a.current_fantasy_per_game)
            })
            .then_with(|| a.player_key.cmp(&b.player_key))
    });
    rows.truncate(top);
    for (index, row) in rows.iter_mut().enumerate() {
        row.rank = index + 1;
    }
    let mut warnings = vec![
        "Sleeper scores are discovery signals, not rest-of-season projections; verify deployment and injury evidence before adding"
            .to_owned(),
        "Goalie sleeper scoring is deferred; this board evaluates skaters only".to_owned(),
    ];
    if baseline_source_gaps > 0 {
        warnings.push(format!(
            "{baseline_source_gaps} candidate(s) existed in the baseline stats source but lacked a complete identity/rate join; no growth or newcomer credit was assigned"
        ));
    }
    FantasySleeperBoardView {
        schema: FANTASY_SLEEPER_BOARD_SCHEMA.to_owned(),
        scoring_scheme: scoring_scheme.into(),
        stats_season: stats_season.into(),
        baseline_season: baseline_season.into(),
        rows,
        warnings,
    }
}

fn score_sleeper(input: FantasySleeperInput) -> FantasySleeperRow {
    let league_scoring_growth = if input.prior_rate_available && input.prior_gp >= 10 {
        ((input.current_fantasy_per_game - input.prior_fantasy_per_game).max(0.0) * 8.0)
            .clamp(0.0, 35.0)
    } else if !input.prior_player_existed {
        (input.current_fantasy_per_game.max(0.0) * 4.0).clamp(0.0, 20.0)
    } else {
        0.0
    };
    let rate_delta = |current: Option<f64>, prior: Option<f64>, weight: f64| match (current, prior)
    {
        (Some(current), Some(prior)) => (current - prior).max(0.0) * weight,
        _ => 0.0,
    };
    let category_rate_growth = if input.prior_rate_available {
        (((input.current_shots_per_game - input.prior_shots_per_game).max(0.0) * 4.0)
            + rate_delta(input.current_hits_per_game, input.prior_hits_per_game, 2.0)
            + rate_delta(
                input.current_blocks_per_game,
                input.prior_blocks_per_game,
                3.0,
            ))
        .clamp(0.0, 20.0)
    } else {
        0.0
    };
    let power_play_growth = if input.prior_rate_available {
        ((input.current_pp_points_per_game - input.prior_pp_points_per_game).max(0.0) * 30.0)
            .clamp(0.0, 15.0)
    } else {
        0.0
    };
    let quiet_slate_value = input.quiet_slate_rate.clamp(0.0, 1.0) * 15.0;
    let position_flexibility =
        (input.platform_positions.len().saturating_sub(1) as f64 * 2.5).clamp(0.0, 5.0);
    let newcomer_opportunity = if !input.prior_player_existed {
        10.0
    } else {
        0.0
    };
    let sample_risk_discount = if input.current_gp < 20 {
        (f64::from(20 - input.current_gp) / 20.0) * 20.0
    } else {
        0.0
    };
    let score = (league_scoring_growth
        + category_rate_growth
        + power_play_growth
        + quiet_slate_value
        + position_flexibility
        + newcomer_opportunity
        - sample_risk_discount)
        .clamp(0.0, 100.0);
    let confidence = match input.current_gp {
        60.. => FantasySleeperConfidence::High,
        30.. => FantasySleeperConfidence::Medium,
        _ => FantasySleeperConfidence::Low,
    };
    let mut reasons = Vec::new();
    if league_scoring_growth > 0.0 {
        reasons.push(format!(
            "league-scored rate rose from {:.2} to {:.2} per game",
            input.prior_fantasy_per_game, input.current_fantasy_per_game
        ));
    }
    if category_rate_growth > 0.0 {
        reasons.push("shots/hits/blocks rate growth".to_owned());
    }
    if power_play_growth > 0.0 {
        reasons.push("power-play production rate growth".to_owned());
    }
    if newcomer_opportunity > 0.0 {
        reasons.push("newcomer or prior-season small sample".to_owned());
    }
    if quiet_slate_value > 0.0 {
        reasons.push(format!(
            "{:.0}% of team games land on quiet slates",
            input.quiet_slate_rate.clamp(0.0, 1.0) * 100.0
        ));
    }
    if sample_risk_discount > 0.0 {
        reasons.push(format!(
            "small-sample discount: {:.1}",
            sample_risk_discount
        ));
    }
    FantasySleeperRow {
        rank: 0,
        player_key: input.player_key,
        player: input.player,
        nhl_team: input.nhl_team,
        platform_positions: input.platform_positions,
        current_gp: input.current_gp,
        current_fantasy_per_game: input.current_fantasy_per_game,
        prior_fantasy_per_game: input.prior_fantasy_per_game,
        score,
        confidence,
        components: FantasySleeperComponents {
            league_scoring_growth,
            category_rate_growth,
            power_play_growth,
            quiet_slate_value,
            position_flexibility,
            newcomer_opportunity,
            sample_risk_discount,
        },
        reasons,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyAcquisitionKind {
    FreeAgentAdd,
    WaiverClaim,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyAcquisitionInput {
    pub effective_at: DateTime<Utc>,
    pub kind: FantasyAcquisitionKind,
    pub counts_toward_limit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyWeekBudgetView {
    pub schema: String,
    pub timezone: String,
    pub week_start: NaiveDate,
    pub week_end: NaiveDate,
    pub acquisition_limit: u8,
    pub acquisitions_used: u8,
    pub acquisitions_remaining: u8,
    pub can_add: bool,
    #[serde(default)]
    pub injury_reserve: u8,
    #[serde(default)]
    pub injury_reserve_active: u8,
    #[serde(default)]
    pub proactive_acquisitions_remaining: u8,
    #[serde(default)]
    pub can_proactively_add: bool,
    #[serde(default)]
    pub injury_reserve_releases_on: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyWaiverWindow {
    pub player_key: String,
    pub dropped_at: DateTime<Utc>,
    pub clears_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyMarketStatus {
    FreeAgent,
    Waivers,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyAcquisitionAvailability {
    pub player_key: String,
    pub status: FantasyMarketStatus,
    pub usable_at: DateTime<Utc>,
    pub usable_now: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyWeeklyMoveInput {
    pub add_player_key: String,
    pub add_player: String,
    pub drop_player_key: String,
    pub drop_player: String,
    pub availability: FantasyAcquisitionAvailability,
    pub incremental_usable_starts: f64,
    pub projected_points_from_incremental_starts: f64,
    pub category_gap_delta: f64,
    pub future_schedule_option_value: f64,
    pub dropped_player_rest_of_week_value: f64,
    pub waiver_reacquisition_cost: f64,
    pub pickup_budget_cost: f64,
    pub uncertainty_discount: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyWeeklyMoveRow {
    pub rank: usize,
    pub add_player_key: String,
    pub add_player: String,
    pub drop_player_key: String,
    pub drop_player: String,
    pub incremental_usable_starts: f64,
    pub projected_value_delta: f64,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyWeeklyPickupView {
    pub schema: String,
    pub budget: FantasyWeekBudgetView,
    pub rows: Vec<FantasyWeeklyMoveRow>,
    pub blocked_waiver_candidates: usize,
    pub warnings: Vec<String>,
}

pub fn build_fantasy_weekly_pickups(
    budget: FantasyWeekBudgetView,
    moves: Vec<FantasyWeeklyMoveInput>,
    top: usize,
) -> Result<FantasyWeeklyPickupView, String> {
    build_fantasy_weekly_pickups_with_reserve_override(budget, moves, top, false, true)
}

pub fn build_fantasy_weekly_pickups_with_reserve_override(
    budget: FantasyWeekBudgetView,
    moves: Vec<FantasyWeeklyMoveInput>,
    top: usize,
    allow_injury_reserve: bool,
    allow_exceptional_override: bool,
) -> Result<FantasyWeeklyPickupView, String> {
    if !budget.can_add {
        return Ok(FantasyWeeklyPickupView {
            schema: FANTASY_WEEKLY_PICKUP_SCHEMA.to_owned(),
            budget,
            rows: Vec::new(),
            blocked_waiver_candidates: moves
                .iter()
                .filter(|candidate| !candidate.availability.usable_now)
                .count(),
            warnings: vec!["weekly acquisition limit reached; no add is legal".to_owned()],
        });
    }
    let reserve_only = !allow_injury_reserve && !budget.can_proactively_add;
    let blocked_waiver_candidates = moves
        .iter()
        .filter(|candidate| !candidate.availability.usable_now)
        .count();
    let mut rows = moves
        .into_iter()
        .filter(|candidate| candidate.availability.usable_now)
        .map(rank_weekly_move)
        .collect::<Result<Vec<_>, _>>()?;
    rows.sort_by(|a, b| {
        b.projected_value_delta
            .total_cmp(&a.projected_value_delta)
            .then_with(|| {
                b.incremental_usable_starts
                    .total_cmp(&a.incremental_usable_starts)
            })
            .then_with(|| a.add_player_key.cmp(&b.add_player_key))
            .then_with(|| a.drop_player_key.cmp(&b.drop_player_key))
    });
    let exceptional_override = reserve_only
        && allow_exceptional_override
        && rows.first().is_some_and(exceptional_reserve_move);
    if reserve_only && !exceptional_override {
        return Ok(FantasyWeeklyPickupView {
            schema: FANTASY_WEEKLY_PICKUP_SCHEMA.to_owned(),
            budget,
            rows: Vec::new(),
            blocked_waiver_candidates,
            warnings: vec![
                "the remaining acquisition budget is reserved for an injury replacement".to_owned(),
            ],
        });
    }
    if exceptional_override {
        rows.retain(exceptional_reserve_move);
        for row in &mut rows {
            row.reasons.push(format!(
                "exceptional reserve override: at least {EXCEPTIONAL_RESERVE_MIN_STARTS:.1} starts and {EXCEPTIONAL_RESERVE_MIN_VALUE:.1} net value"
            ));
        }
    }
    for (index, row) in rows.iter_mut().enumerate() {
        row.rank = index + 1;
    }
    rows.truncate(top.max(1));
    let mut warnings = Vec::new();
    if exceptional_override {
        warnings.push(
            "exceptional healthy-roster value justifies reviewing the protected final acquisition"
                .to_owned(),
        );
    }
    if blocked_waiver_candidates > 0 {
        warnings.push(format!(
            "{blocked_waiver_candidates} add/drop candidate(s) are blocked by waivers"
        ));
    }
    if rows
        .first()
        .is_some_and(|row| row.projected_value_delta <= 0.0)
    {
        warnings.push("no evaluated move has a positive projected value delta".to_owned());
    }
    Ok(FantasyWeeklyPickupView {
        schema: FANTASY_WEEKLY_PICKUP_SCHEMA.to_owned(),
        budget,
        rows,
        blocked_waiver_candidates,
        warnings,
    })
}

fn exceptional_reserve_move(row: &FantasyWeeklyMoveRow) -> bool {
    row.projected_value_delta >= EXCEPTIONAL_RESERVE_MIN_VALUE
        && row.incremental_usable_starts >= EXCEPTIONAL_RESERVE_MIN_STARTS
}

fn rank_weekly_move(candidate: FantasyWeeklyMoveInput) -> Result<FantasyWeeklyMoveRow, String> {
    for (label, value) in [
        (
            "incremental_usable_starts",
            candidate.incremental_usable_starts,
        ),
        (
            "projected_points_from_incremental_starts",
            candidate.projected_points_from_incremental_starts,
        ),
        ("category_gap_delta", candidate.category_gap_delta),
        (
            "future_schedule_option_value",
            candidate.future_schedule_option_value,
        ),
        (
            "dropped_player_rest_of_week_value",
            candidate.dropped_player_rest_of_week_value,
        ),
        (
            "waiver_reacquisition_cost",
            candidate.waiver_reacquisition_cost,
        ),
        ("pickup_budget_cost", candidate.pickup_budget_cost),
        ("uncertainty_discount", candidate.uncertainty_discount),
    ] {
        if !value.is_finite() {
            return Err(format!("{} has non-finite {label}", candidate.add_player));
        }
    }
    let projected_value_delta = candidate.projected_points_from_incremental_starts
        + candidate.category_gap_delta
        + candidate.future_schedule_option_value
        - candidate.dropped_player_rest_of_week_value
        - candidate.waiver_reacquisition_cost
        - candidate.pickup_budget_cost
        - candidate.uncertainty_discount;
    let mut reasons = vec![
        format!(
            "{:.1} incremental usable starts",
            candidate.incremental_usable_starts
        ),
        format!(
            "{:.1} projected points from those starts",
            candidate.projected_points_from_incremental_starts
        ),
        format!(
            "{:.1} rest-of-week value surrendered",
            candidate.dropped_player_rest_of_week_value
        ),
    ];
    if candidate.future_schedule_option_value != 0.0 {
        reasons.push(format!(
            "{:+.1} saved-playoff-calendar retention value",
            candidate.future_schedule_option_value
        ));
    }
    Ok(FantasyWeeklyMoveRow {
        rank: 0,
        add_player_key: candidate.add_player_key,
        add_player: candidate.add_player,
        drop_player_key: candidate.drop_player_key,
        drop_player: candidate.drop_player,
        incremental_usable_starts: candidate.incremental_usable_starts,
        projected_value_delta,
        reasons,
    })
}

pub fn build_fantasy_week_budget(
    now: DateTime<Utc>,
    timezone: &str,
    acquisition_limit: u8,
    acquisitions: &[FantasyAcquisitionInput],
) -> Result<FantasyWeekBudgetView, String> {
    let timezone_parsed = timezone
        .parse::<Tz>()
        .map_err(|_| format!("unsupported IANA timezone '{timezone}'"))?;
    let local_date = now.with_timezone(&timezone_parsed).date_naive();
    let week_start =
        local_date - Duration::days(local_date.weekday().num_days_from_monday() as i64);
    let week_end = week_start + Duration::days(6);
    let used = acquisitions
        .iter()
        .filter(|event| {
            let date = event
                .effective_at
                .with_timezone(&timezone_parsed)
                .date_naive();
            event.counts_toward_limit && date >= week_start && date <= week_end
        })
        .count()
        .min(u8::MAX as usize) as u8;
    let remaining = acquisition_limit.saturating_sub(used);
    Ok(FantasyWeekBudgetView {
        schema: FANTASY_WEEK_BUDGET_SCHEMA.to_owned(),
        timezone: timezone.to_owned(),
        week_start,
        week_end,
        acquisition_limit,
        acquisitions_used: used,
        acquisitions_remaining: remaining,
        can_add: remaining > 0,
        injury_reserve: 0,
        injury_reserve_active: 0,
        proactive_acquisitions_remaining: remaining,
        can_proactively_add: remaining > 0,
        injury_reserve_releases_on: None,
    })
}

pub fn apply_fantasy_pickup_reserve(
    mut budget: FantasyWeekBudgetView,
    evaluation_date: NaiveDate,
    injury_reserve: u8,
    release_weekday_from_monday: u8,
) -> Result<FantasyWeekBudgetView, String> {
    if !(budget.week_start..=budget.week_end).contains(&evaluation_date) {
        return Err(format!(
            "evaluation date {evaluation_date} is outside budget week {} through {}",
            budget.week_start, budget.week_end
        ));
    }
    if release_weekday_from_monday > 6 {
        return Err("injury reserve release weekday must be between 0 and 6".to_owned());
    }
    let reserve = injury_reserve.min(budget.acquisition_limit);
    let releases_on = budget.week_start + Duration::days(i64::from(release_weekday_from_monday));
    let active = if evaluation_date < releases_on {
        reserve.min(budget.acquisitions_remaining)
    } else {
        0
    };
    let proactive_remaining = budget.acquisitions_remaining.saturating_sub(active);
    budget.injury_reserve = reserve;
    budget.injury_reserve_active = active;
    budget.proactive_acquisitions_remaining = proactive_remaining;
    budget.can_proactively_add = proactive_remaining > 0;
    budget.injury_reserve_releases_on = Some(releases_on);
    Ok(budget)
}

pub fn fantasy_waiver_window(
    player_key: impl Into<String>,
    dropped_at: DateTime<Utc>,
    waiver_days: u8,
) -> FantasyWaiverWindow {
    FantasyWaiverWindow {
        player_key: player_key.into(),
        dropped_at,
        clears_at: dropped_at + Duration::days(i64::from(waiver_days)),
    }
}

pub fn fantasy_acquisition_availability(
    player_key: impl Into<String>,
    now: DateTime<Utc>,
    waiver: Option<&FantasyWaiverWindow>,
) -> FantasyAcquisitionAvailability {
    let player_key = player_key.into();
    match waiver.filter(|waiver| waiver.clears_at > now) {
        Some(waiver) => FantasyAcquisitionAvailability {
            player_key,
            status: FantasyMarketStatus::Waivers,
            usable_at: waiver.clears_at,
            usable_now: false,
        },
        None => FantasyAcquisitionAvailability {
            player_key,
            status: FantasyMarketStatus::FreeAgent,
            usable_at: now,
            usable_now: true,
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyDraftIdentityInput {
    pub player_key: String,
    pub display_name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyTakenResolutionStatus {
    Matched,
    Duplicate,
    Ambiguous,
    Unresolved,
    Empty,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyTakenPlayerRow {
    pub row_number: u32,
    pub supplied_name: String,
    pub normalized_name: Option<String>,
    pub matched_player_key: Option<String>,
    pub matched_player: Option<String>,
    pub status: FantasyTakenResolutionStatus,
    pub candidates: Vec<String>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyTakenImportView {
    pub schema: String,
    pub rows: Vec<FantasyTakenPlayerRow>,
    pub matched_player_keys: Vec<String>,
    pub matched: usize,
    pub duplicates: usize,
    pub ambiguous: usize,
    pub unresolved: usize,
    pub empty: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyEligibilityImportStatus {
    Imported,
    Duplicate,
    Ambiguous,
    Unresolved,
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyEligibilityImportRow {
    pub row_number: u32,
    pub supplied_name: String,
    pub normalized_name: Option<String>,
    pub matched_player_key: Option<String>,
    pub positions: Vec<Position>,
    pub status: FantasyEligibilityImportStatus,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyEligibilityImportView {
    pub schema: String,
    pub rows: Vec<FantasyEligibilityImportRow>,
    pub imported: usize,
    pub duplicates: usize,
    pub ambiguous: usize,
    pub unresolved: usize,
    pub invalid: usize,
}

pub fn import_fantasy_platform_eligibility(
    input: &str,
    identities: &[FantasyDraftIdentityInput],
) -> Result<FantasyEligibilityImportView, String> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(Cursor::new(input));
    let headers = reader
        .headers()
        .map_err(|error| format!("invalid eligibility CSV header: {error}"))?
        .clone();
    let name_column = headers.iter().position(is_player_name_header);
    let first_name_column = headers
        .iter()
        .position(|header| normalize_name(header) == "first name");
    let last_name_column = headers
        .iter()
        .position(|header| normalize_name(header) == "last name");
    if name_column.is_none() && (first_name_column.is_none() || last_name_column.is_none()) {
        return Err(
            "eligibility CSV requires Player, Player Name, Name, Full Name, or First Name + Last Name"
                .to_owned(),
        );
    }
    let position_column = headers
        .iter()
        .position(is_eligibility_header)
        .ok_or_else(|| {
            "eligibility CSV requires Position, Positions, Eligible Positions, or Pos".to_owned()
        })?;
    let mut identity_index = BTreeMap::<String, BTreeSet<usize>>::new();
    for (index, identity) in identities.iter().enumerate() {
        for name in std::iter::once(&identity.display_name).chain(identity.aliases.iter()) {
            let normalized = normalize_name(name);
            if !normalized.is_empty() {
                identity_index.entry(normalized).or_default().insert(index);
            }
        }
    }
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record.map_err(|error| format!("invalid eligibility CSV: {error}"))?;
        let supplied_name = if let Some(column) = name_column {
            record.get(column).unwrap_or("").trim().to_owned()
        } else {
            let first = record
                .get(first_name_column.expect("validated first-name column"))
                .unwrap_or("")
                .trim();
            let last = record
                .get(last_name_column.expect("validated last-name column"))
                .unwrap_or("")
                .trim();
            format!("{first} {last}").trim().to_owned()
        };
        let normalized = normalize_name(&supplied_name);
        let positions_text = record.get(position_column).unwrap_or("");
        let parsed_positions = parse_platform_positions(positions_text);
        let (status, matched_player_key, positions, message) = if normalized.is_empty() {
            (
                FantasyEligibilityImportStatus::Invalid,
                None,
                Vec::new(),
                Some("player name is empty".to_owned()),
            )
        } else if !seen.insert(normalized.clone()) {
            (
                FantasyEligibilityImportStatus::Duplicate,
                None,
                parsed_positions.unwrap_or_default(),
                Some("duplicate player eligibility row".to_owned()),
            )
        } else if let Err(message) = parsed_positions {
            (
                FantasyEligibilityImportStatus::Invalid,
                None,
                Vec::new(),
                Some(message),
            )
        } else {
            let positions = parsed_positions.expect("validated positions");
            match identity_index.get(&normalized) {
                Some(matches) if matches.len() == 1 => {
                    let identity = &identities[*matches.iter().next().expect("one match")];
                    (
                        FantasyEligibilityImportStatus::Imported,
                        Some(identity.player_key.clone()),
                        positions,
                        None,
                    )
                }
                Some(_) => (
                    FantasyEligibilityImportStatus::Ambiguous,
                    None,
                    positions,
                    Some("name matches multiple canonical players".to_owned()),
                ),
                None => (
                    FantasyEligibilityImportStatus::Unresolved,
                    None,
                    positions,
                    Some("name did not match the current player pool".to_owned()),
                ),
            }
        };
        rows.push(FantasyEligibilityImportRow {
            row_number: (index + 2) as u32,
            supplied_name,
            normalized_name: (!normalized.is_empty()).then_some(normalized),
            matched_player_key,
            positions,
            status,
            message,
        });
    }
    Ok(FantasyEligibilityImportView {
        schema: FANTASY_ELIGIBILITY_IMPORT_SCHEMA.to_owned(),
        imported: count_eligibility_status(&rows, FantasyEligibilityImportStatus::Imported),
        duplicates: count_eligibility_status(&rows, FantasyEligibilityImportStatus::Duplicate),
        ambiguous: count_eligibility_status(&rows, FantasyEligibilityImportStatus::Ambiguous),
        unresolved: count_eligibility_status(&rows, FantasyEligibilityImportStatus::Unresolved),
        invalid: count_eligibility_status(&rows, FantasyEligibilityImportStatus::Invalid),
        rows,
    })
}

fn count_eligibility_status(
    rows: &[FantasyEligibilityImportRow],
    status: FantasyEligibilityImportStatus,
) -> usize {
    rows.iter().filter(|row| row.status == status).count()
}

fn is_eligibility_header(value: &str) -> bool {
    matches!(
        normalize_name(value).as_str(),
        "position" | "positions" | "eligible positions" | "position eligibility" | "pos"
    )
}

fn parse_platform_positions(value: &str) -> Result<Vec<Position>, String> {
    let mut positions = Vec::new();
    for token in value
        .to_uppercase()
        .split(|character: char| {
            character == ',' || character == '/' || character == ';' || character.is_whitespace()
        })
        .filter(|token| !token.is_empty())
    {
        let position = match token {
            "C" => Position::Center,
            "LW" | "L" => Position::LeftWing,
            "RW" | "R" => Position::RightWing,
            "D" => Position::Defense,
            "G" => Position::Goalie,
            // Yahoo includes the generic roster slot in every skater's
            // eligibility (for example `C,Util`).  It is not a player
            // position and must not invalidate the actual positions.
            "UTIL" => continue,
            other => return Err(format!("unsupported platform position '{other}'")),
        };
        if !positions.contains(&position) {
            positions.push(position);
        }
    }
    if positions.is_empty() {
        return Err("platform eligibility is empty".to_owned());
    }
    Ok(positions)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftCandidateInput {
    pub player_key: String,
    pub player: String,
    pub nhl_team: String,
    pub platform_positions: Vec<Position>,
    /// Full-season player value under the active fantasy scoring scheme.
    pub league_scored_quality: f64,
    /// Replacement-level value for this player's scarcest eligible position.
    pub replacement_level: f64,
    /// Starts newly usable after daily slot optimization, not raw scheduled games.
    pub incremental_usable_starts: f64,
    pub quiet_slate_games: f64,
    /// Exact-date collision rate against the current roster, from 0 through 1.
    pub schedule_collision_rate: f64,
    /// Legal active-start change over the configured fantasy playoff window.
    #[serde(default)]
    pub playoff_incremental_usable_starts: f64,
    /// Legal active-lineup value change over the configured playoff window.
    #[serde(default)]
    pub playoff_usable_value_delta: f64,
    /// Already-scaled deduction for injury, role, or evidence uncertainty.
    pub risk_penalty: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftValueComponents {
    pub league_scored_quality: f64,
    pub starter_gap_value: f64,
    pub positional_scarcity: f64,
    pub multi_position_flexibility: f64,
    pub incremental_usable_starts: f64,
    pub quiet_slate_value: f64,
    pub schedule_diversity: f64,
    pub collision_cost: f64,
    pub playoff_fit_value: f64,
    pub risk_penalty: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftCandidateRow {
    pub rank: usize,
    pub player_key: String,
    pub player: String,
    pub nhl_team: String,
    pub platform_positions: Vec<Position>,
    pub draft_value: f64,
    pub fills_open_starter: bool,
    pub best_open_slot: Option<FantasyActiveSlotKind>,
    pub components: FantasyDraftValueComponents,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftPositionLeader {
    pub slot_kind: FantasyActiveSlotKind,
    pub player_key: String,
    pub player: String,
    pub draft_value: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftBoardView {
    pub schema: String,
    pub scoring_scheme: String,
    pub scoring_season: String,
    pub open_slots: Vec<FantasyActiveSlot>,
    pub available_players: usize,
    pub excluded_taken_players: usize,
    pub rows: Vec<FantasyDraftCandidateRow>,
    pub position_leaders: Vec<FantasyDraftPositionLeader>,
    pub fallback_pick: Option<FantasyDraftCandidateRow>,
    pub taken_import: FantasyTakenImportView,
    pub eligibility_import: Option<FantasyEligibilityImportView>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyDraftSimulationStrategy {
    Balanced,
    YouthUpside,
    ScheduleFirst,
}

impl FantasyDraftSimulationStrategy {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::YouthUpside => "Youth-Upside",
            Self::ScheduleFirst => "Schedule-First",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftSimulationCandidateInput {
    pub candidate: FantasyDraftCandidateRow,
    /// Age on the simulation date. Missing age receives no youth adjustment.
    pub age: Option<u8>,
    /// Expected public draft order. Lower ranks are selected first by opponents.
    /// When absent, the IceLines board rank is used as the market proxy.
    pub market_rank: Option<usize>,
    /// Expected fantasy points per scheduled game for calendar optimization.
    #[serde(default)]
    pub projected_per_game: f64,
    /// Official regular-season dates for the player's current NHL team.
    #[serde(default)]
    pub scheduled_dates: BTreeSet<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftCalendarPlayerInput {
    pub player_key: String,
    pub player: String,
    pub nhl_team: String,
    pub platform_positions: Vec<Position>,
    pub projected_per_game: f64,
    #[serde(default)]
    pub scheduled_dates: BTreeSet<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyDraftCalendarDateInput {
    pub date: NaiveDate,
    pub nhl_games: usize,
    pub quiet_slate: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftSimulationInput {
    pub league_size: usize,
    pub draft_slot: usize,
    pub rounds: usize,
    #[serde(default = "default_current_overall_pick")]
    pub current_overall_pick: usize,
    pub scoring_scheme: String,
    pub scoring_season: String,
    pub rules: FantasyAssistantRules,
    pub open_slots: Vec<FantasyActiveSlot>,
    #[serde(default)]
    pub initial_roster: Vec<FantasyDraftCalendarPlayerInput>,
    #[serde(default)]
    pub calendar: Vec<FantasyDraftCalendarDateInput>,
    #[serde(default)]
    pub minimum_goalie_appearances: usize,
    #[serde(default = "default_replacement_scenarios")]
    pub replacement_scenarios: usize,
    #[serde(default)]
    pub initial_team_counts: BTreeMap<String, usize>,
    #[serde(default)]
    pub initial_goalies: usize,
    /// Maximum goalies allowed in a simulated roster. `None` leaves the bench
    /// unrestricted; callers should normally use active G slots plus one.
    #[serde(default)]
    pub max_goalies: Option<usize>,
    /// Picks beyond the next user turn treated as the market uncertainty band.
    /// A one-round buffer is a conservative default for sparse ADP inputs.
    #[serde(default)]
    pub market_rank_buffer: usize,
    pub candidates: Vec<FantasyDraftSimulationCandidateInput>,
    pub strategies: Vec<FantasyDraftSimulationStrategy>,
}

fn default_current_overall_pick() -> usize {
    1
}

const fn default_replacement_scenarios() -> usize {
    3
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftSimulationPickRow {
    pub round: usize,
    pub overall_pick: usize,
    pub player_key: String,
    pub player: String,
    pub nhl_team: String,
    pub platform_positions: Vec<Position>,
    pub age: Option<u8>,
    pub market_rank: Option<usize>,
    pub filled_slot: Option<FantasyActiveSlotKind>,
    pub draft_value: f64,
    pub strategy_value: f64,
    pub fallback_player: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftSimulationWeekRow {
    pub week_start: NaiveDate,
    pub week_end: NaiveDate,
    pub scheduled_player_games: usize,
    pub usable_starts: usize,
    pub benched_player_games: usize,
    pub quiet_slate_starts: usize,
    pub projected_active_points: f64,
    /// Empty active slots weighted by the fraction of NHL teams playing that day.
    pub activity_weighted_open_slots: f64,
    /// Scheduled team-game opportunities for active goalies. This is not a
    /// confirmed-start forecast.
    pub goalie_start_opportunities: usize,
    pub goalie_minimum_met: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftReplacementScenarioRow {
    pub week_start: NaiveDate,
    pub injured_player_key: String,
    pub injured_player: String,
    pub injured_positions: Vec<Position>,
    pub replacement_player_key: String,
    pub replacement_player: String,
    pub replacement_team: String,
    pub replacement_positions: Vec<Position>,
    pub replacement_market_rank: Option<usize>,
    pub usable_starts_without_replacement: usize,
    pub usable_starts_with_replacement: usize,
    pub projected_points_without_replacement: f64,
    pub projected_points_with_replacement: f64,
    pub goalie_minimum_met_with_replacement: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftSimulationPath {
    pub strategy: FantasyDraftSimulationStrategy,
    pub label: String,
    pub picks: Vec<FantasyDraftSimulationPickRow>,
    pub projected_draft_value: f64,
    pub projected_league_scored_quality: f64,
    pub unique_nhl_teams: usize,
    pub team_distribution: BTreeMap<String, usize>,
    pub remaining_open_slots: Vec<FantasyActiveSlot>,
    pub calendar_weeks: Vec<FantasyDraftSimulationWeekRow>,
    pub stress_weeks: Vec<FantasyDraftSimulationWeekRow>,
    pub replacement_scenarios: Vec<FantasyDraftReplacementScenarioRow>,
    pub total_usable_starts: usize,
    pub total_benched_player_games: usize,
    pub total_quiet_slate_starts: usize,
    pub activity_weighted_open_slots: f64,
    pub goalie_minimum_risk_weeks: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDraftSimulationView {
    pub schema: String,
    pub league_size: usize,
    pub draft_slot: usize,
    pub rounds: usize,
    pub current_overall_pick: usize,
    pub scoring_scheme: String,
    pub scoring_season: String,
    pub snake_picks: Vec<usize>,
    pub paths: Vec<FantasyDraftSimulationPath>,
    pub warnings: Vec<String>,
}

pub fn fantasy_snake_pick_numbers(
    league_size: usize,
    draft_slot: usize,
    rounds: usize,
) -> Result<Vec<usize>, String> {
    if league_size < 2 {
        return Err("league_size must be at least 2".to_owned());
    }
    if draft_slot == 0 || draft_slot > league_size {
        return Err(format!("draft_slot must be between 1 and {league_size}"));
    }
    if rounds == 0 {
        return Err("rounds must be at least 1".to_owned());
    }
    Ok((1..=rounds)
        .map(|round| {
            let within_round = if round % 2 == 1 {
                draft_slot
            } else {
                league_size - draft_slot + 1
            };
            (round - 1) * league_size + within_round
        })
        .collect())
}

pub fn build_fantasy_draft_simulation(
    input: FantasyDraftSimulationInput,
) -> Result<FantasyDraftSimulationView, String> {
    input.rules.validate()?;
    let snake_picks =
        fantasy_snake_pick_numbers(input.league_size, input.draft_slot, input.rounds)?;
    let total_picks = input.league_size.saturating_mul(input.rounds);
    if input.current_overall_pick == 0 || input.current_overall_pick > total_picks {
        return Err(format!(
            "current_overall_pick must be between 1 and {total_picks}"
        ));
    }
    if input.candidates.is_empty() {
        return Err("draft simulation requires at least one candidate".to_owned());
    }
    if input.strategies.is_empty() {
        return Err("draft simulation requires at least one strategy".to_owned());
    }

    let mut warnings = Vec::new();
    if input
        .candidates
        .iter()
        .all(|candidate| candidate.market_rank.is_none())
    {
        warnings.push(
            "no market ranks were supplied; opponent picks use the IceLines draft-board order"
                .to_owned(),
        );
    }
    if input
        .strategies
        .contains(&FantasyDraftSimulationStrategy::YouthUpside)
        && input
            .candidates
            .iter()
            .all(|candidate| candidate.age.is_none())
    {
        warnings
            .push("player ages were unavailable; Youth-Upside has no age adjustment".to_owned());
    }
    warnings.push(
        "opponent selections are deterministic market-order estimates, not calibrated pick probabilities"
            .to_owned(),
    );
    if input.calendar.is_empty() {
        warnings.push(
            "official schedule dates were unavailable; exact calendar and replacement scenarios are empty"
                .to_owned(),
        );
    } else {
        warnings.push(
            "calendar totals rerun legal daily assignments for the completed simulated roster; activity-weighted open slots discount empty slots on light NHL dates"
                .to_owned(),
        );
    }
    if input.minimum_goalie_appearances > 0 {
        warnings.push(format!(
            "goalie safety compares {} required weekly appearance(s) with scheduled team-game opportunities; confirmed starts still require in-season goalie evidence",
            input.minimum_goalie_appearances
        ));
    }
    if input.replacement_scenarios > 0 {
        warnings.push(format!(
            "injury replacements screen the best {DRAFT_REPLACEMENT_POOL_LIMIT} IceLines values left after every simulated league draft pick, then exactly evaluate the top {DRAFT_REPLACEMENT_WEEK_LIMIT} scheduled fits for each stress week"
        ));
    }
    if input
        .strategies
        .contains(&FantasyDraftSimulationStrategy::ScheduleFirst)
        && !input.calendar.is_empty()
    {
        warnings.push(format!(
            "Schedule-First exactly evaluates the top {DRAFT_EXACT_CALENDAR_CANDIDATE_LIMIT} proxy-ranked legal candidates at each user pick within the market uncertainty band"
        ));
    }

    let paths = input
        .strategies
        .iter()
        .copied()
        .map(|strategy| simulate_draft_path(&input, &snake_picks, strategy))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(FantasyDraftSimulationView {
        schema: FANTASY_DRAFT_SIMULATION_SCHEMA.to_owned(),
        league_size: input.league_size,
        draft_slot: input.draft_slot,
        rounds: input.rounds,
        current_overall_pick: input.current_overall_pick,
        scoring_scheme: input.scoring_scheme,
        scoring_season: input.scoring_season,
        snake_picks,
        paths,
        warnings,
    })
}

fn simulate_draft_path(
    input: &FantasyDraftSimulationInput,
    snake_picks: &[usize],
    strategy: FantasyDraftSimulationStrategy,
) -> Result<FantasyDraftSimulationPath, String> {
    let user_picks = snake_picks.iter().copied().collect::<BTreeSet<_>>();
    let mut available = input
        .candidates
        .iter()
        .map(|candidate| (candidate.candidate.player_key.clone(), candidate.clone()))
        .collect::<BTreeMap<_, _>>();
    let mut open_slots = input.open_slots.clone();
    let mut team_distribution = input.initial_team_counts.clone();
    let mut goalie_count = input.initial_goalies;
    let mut roster = input.initial_roster.clone();
    let mut picks = Vec::new();

    for overall_pick in input.current_overall_pick..=input.league_size * input.rounds {
        if available.is_empty() {
            break;
        }
        if !user_picks.contains(&overall_pick) {
            let opponent_pick = available
                .values()
                .min_by(|a, b| market_order(a).cmp(&market_order(b)))
                .map(|candidate| candidate.candidate.player_key.clone())
                .expect("available candidate exists");
            available.remove(&opponent_pick);
            continue;
        }

        let future_user_picks = user_picks.range((overall_pick + 1)..).count();
        let next_user_pick = user_picks.range((overall_pick + 1)..).next().copied();
        let eligible = available
            .values()
            .filter(|candidate| {
                let goalie = candidate
                    .candidate
                    .platform_positions
                    .contains(&Position::Goalie);
                !goalie || input.max_goalies.is_none_or(|limit| goalie_count < limit)
            })
            .filter(|candidate| {
                selection_preserves_slot_feasibility(
                    &candidate.candidate.platform_positions,
                    &open_slots,
                    future_user_picks,
                )
            })
            .collect::<Vec<_>>();
        if eligible.is_empty() {
            return Err(format!(
                "no legal candidate remains for overall pick {overall_pick}; review position and goalie limits"
            ));
        }
        let baseline_calendar = (strategy == FantasyDraftSimulationStrategy::ScheduleFirst
            && !input.calendar.is_empty())
        .then(|| {
            input
                .calendar
                .iter()
                .map(|date| {
                    (
                        date.date,
                        calendar_day_metrics(&input.rules, &roster, date.date),
                    )
                })
                .collect::<BTreeMap<_, _>>()
        });
        let exact_fit_limit = next_user_pick
            .unwrap_or(overall_pick)
            .saturating_add(input.market_rank_buffer);
        let mut exact_candidates = eligible.clone();
        exact_candidates.sort_by(|a, b| {
            strategy_value(
                b,
                strategy,
                &open_slots,
                &team_distribution,
                market_availability_value(
                    b.market_rank,
                    overall_pick,
                    next_user_pick,
                    input.market_rank_buffer,
                ),
                0.0,
            )
            .total_cmp(&strategy_value(
                a,
                strategy,
                &open_slots,
                &team_distribution,
                market_availability_value(
                    a.market_rank,
                    overall_pick,
                    next_user_pick,
                    input.market_rank_buffer,
                ),
                0.0,
            ))
        });
        exact_candidates.truncate(DRAFT_EXACT_CALENDAR_CANDIDATE_LIMIT);
        let exact_candidate_keys = exact_candidates
            .into_iter()
            .map(|candidate| candidate.candidate.player_key.as_str())
            .collect::<BTreeSet<_>>();
        let mut ranked = eligible
            .into_iter()
            .map(|candidate| {
                let exact_calendar_value = baseline_calendar
                    .as_ref()
                    .filter(|_| {
                        exact_candidate_keys.contains(candidate.candidate.player_key.as_str())
                            && candidate.market_rank.unwrap_or(candidate.candidate.rank)
                                <= exact_fit_limit
                    })
                    .map_or(0.0, |baseline| {
                        exact_calendar_fit(input, &roster, candidate, baseline)
                    });
                let value = strategy_value(
                    candidate,
                    strategy,
                    &open_slots,
                    &team_distribution,
                    market_availability_value(
                        candidate.market_rank,
                        overall_pick,
                        next_user_pick,
                        input.market_rank_buffer,
                    ),
                    exact_calendar_value,
                );
                (candidate, value)
            })
            .collect::<Vec<_>>();
        ranked.sort_by(|(a, a_value), (b, b_value)| {
            b_value
                .total_cmp(a_value)
                .then_with(|| market_order(a).cmp(&market_order(b)))
                .then_with(|| a.candidate.player_key.cmp(&b.candidate.player_key))
        });
        let selected = ranked[0].0.clone();
        let fallback_player = ranked
            .get(1)
            .map(|(candidate, _)| candidate.candidate.player.clone());
        let strategy_value = ranked[0].1;
        let filled_slot =
            consume_open_slot(&mut open_slots, &selected.candidate.platform_positions);
        if selected
            .candidate
            .platform_positions
            .contains(&Position::Goalie)
        {
            goalie_count += 1;
        }
        *team_distribution
            .entry(selected.candidate.nhl_team.clone())
            .or_default() += 1;
        roster.push(calendar_player(&selected));
        let round = (overall_pick - 1) / input.league_size + 1;
        picks.push(FantasyDraftSimulationPickRow {
            round,
            overall_pick,
            player_key: selected.candidate.player_key.clone(),
            player: selected.candidate.player.clone(),
            nhl_team: selected.candidate.nhl_team.clone(),
            platform_positions: selected.candidate.platform_positions.clone(),
            age: selected.age,
            market_rank: selected.market_rank,
            filled_slot,
            draft_value: selected.candidate.draft_value,
            strategy_value,
            fallback_player,
        });
        available.remove(&selected.candidate.player_key);
    }

    let calendar_weeks = evaluate_calendar_weeks(input, &roster);
    let stress_weeks = select_stress_weeks(&calendar_weeks, input.replacement_scenarios);
    let replacement_scenarios =
        build_replacement_scenarios(input, &roster, available.values(), &stress_weeks);

    Ok(FantasyDraftSimulationPath {
        strategy,
        label: strategy.label().to_owned(),
        projected_draft_value: picks.iter().map(|pick| pick.draft_value).sum(),
        projected_league_scored_quality: picks
            .iter()
            .filter_map(|pick| {
                input
                    .candidates
                    .iter()
                    .find(|candidate| candidate.candidate.player_key == pick.player_key)
                    .map(|candidate| candidate.candidate.components.league_scored_quality)
            })
            .sum(),
        unique_nhl_teams: team_distribution.len(),
        team_distribution,
        remaining_open_slots: open_slots,
        total_usable_starts: calendar_weeks.iter().map(|week| week.usable_starts).sum(),
        total_benched_player_games: calendar_weeks
            .iter()
            .map(|week| week.benched_player_games)
            .sum(),
        total_quiet_slate_starts: calendar_weeks
            .iter()
            .map(|week| week.quiet_slate_starts)
            .sum(),
        activity_weighted_open_slots: calendar_weeks
            .iter()
            .map(|week| week.activity_weighted_open_slots)
            .sum(),
        goalie_minimum_risk_weeks: calendar_weeks
            .iter()
            .filter(|week| !week.goalie_minimum_met)
            .count(),
        calendar_weeks,
        stress_weeks,
        replacement_scenarios,
        picks,
    })
}

fn selection_preserves_slot_feasibility(
    positions: &[Position],
    open_slots: &[FantasyActiveSlot],
    future_user_picks: usize,
) -> bool {
    let mut remaining = open_slots.to_vec();
    let _ = consume_open_slot(&mut remaining, positions);
    remaining.len() <= future_user_picks
}

fn market_order(candidate: &FantasyDraftSimulationCandidateInput) -> (usize, usize, String) {
    (
        candidate.market_rank.unwrap_or(candidate.candidate.rank),
        candidate.candidate.rank,
        candidate.candidate.player_key.clone(),
    )
}

fn strategy_value(
    candidate: &FantasyDraftSimulationCandidateInput,
    strategy: FantasyDraftSimulationStrategy,
    open_slots: &[FantasyActiveSlot],
    team_distribution: &BTreeMap<String, usize>,
    availability_value: f64,
    exact_calendar_value: f64,
) -> f64 {
    let row = &candidate.candidate;
    let fills_open = open_slots
        .iter()
        .any(|slot| slot.kind.accepts(&row.platform_positions));
    let open_slot_value = if fills_open { 8.0 } else { 0.0 };
    let same_team = team_distribution
        .get(&row.nhl_team)
        .copied()
        .unwrap_or_default() as f64;
    match strategy {
        FantasyDraftSimulationStrategy::Balanced => {
            row.draft_value + open_slot_value + availability_value
        }
        FantasyDraftSimulationStrategy::YouthUpside => {
            let youth_value = candidate.age.map_or(0.0, |age| {
                (29_i16 - i16::from(age)).clamp(-4, 8) as f64 * 1.5
            });
            row.draft_value + open_slot_value + youth_value + availability_value
        }
        FantasyDraftSimulationStrategy::ScheduleFirst => {
            let team_diversity = if same_team == 0.0 {
                5.0
            } else {
                -8.0 * same_team
            };
            row.draft_value
                + open_slot_value
                + row.components.quiet_slate_value * 0.75
                + row.components.schedule_diversity
                - row.components.collision_cost
                + row.components.multi_position_flexibility * 0.5
                + team_diversity
                + availability_value
                + exact_calendar_value
        }
    }
}

fn calendar_player(
    candidate: &FantasyDraftSimulationCandidateInput,
) -> FantasyDraftCalendarPlayerInput {
    FantasyDraftCalendarPlayerInput {
        player_key: candidate.candidate.player_key.clone(),
        player: candidate.candidate.player.clone(),
        nhl_team: candidate.candidate.nhl_team.clone(),
        platform_positions: candidate.candidate.platform_positions.clone(),
        projected_per_game: candidate.projected_per_game,
        scheduled_dates: candidate.scheduled_dates.clone(),
    }
}

#[derive(Debug, Clone, Copy)]
struct DailyCalendarMetrics {
    usable_starts: usize,
    benched_player_games: usize,
    projected_active_points: f64,
    goalie_start_opportunities: usize,
}

fn calendar_day_metrics(
    rules: &FantasyAssistantRules,
    roster: &[FantasyDraftCalendarPlayerInput],
    date: NaiveDate,
) -> DailyCalendarMetrics {
    let players = roster
        .iter()
        .filter(|player| player.scheduled_dates.contains(&date))
        .map(|player| FantasyLineupPlayerInput {
            player_key: player.player_key.clone(),
            display_name: player.player.clone(),
            nhl_team: player.nhl_team.clone(),
            platform_positions: player.platform_positions.clone(),
            projected_value: player.projected_per_game,
            has_game: true,
            status: FantasyPlayerAvailabilityStatus::Healthy,
            locked_slot: None,
            locked: false,
        })
        .collect::<Vec<_>>();
    let player_refs = players.iter().collect::<Vec<_>>();
    let slots = rules.expanded_active_slots();
    let matched = maximum_weight_assignment(&player_refs, &slots);
    DailyCalendarMetrics {
        usable_starts: matched.len(),
        benched_player_games: players.len().saturating_sub(matched.len()),
        projected_active_points: matched
            .iter()
            .map(|(player_index, _)| players[*player_index].projected_value)
            .sum(),
        goalie_start_opportunities: matched
            .iter()
            .filter(|(_, slot_index)| slots[*slot_index].kind == FantasyActiveSlotKind::Goalie)
            .count(),
    }
}

fn exact_calendar_fit(
    input: &FantasyDraftSimulationInput,
    roster: &[FantasyDraftCalendarPlayerInput],
    candidate: &FantasyDraftSimulationCandidateInput,
    baseline: &BTreeMap<NaiveDate, DailyCalendarMetrics>,
) -> f64 {
    if candidate.scheduled_dates.is_empty() {
        return 0.0;
    }
    let mut after_roster = roster.to_vec();
    after_roster.push(calendar_player(candidate));
    let quiet_dates = input
        .calendar
        .iter()
        .filter(|date| date.quiet_slate)
        .map(|date| date.date)
        .collect::<BTreeSet<_>>();
    let mut baseline_usable = 0;
    let mut after_usable = 0;
    let mut baseline_benched = 0;
    let mut after_benched = 0;
    let mut baseline_quiet = 0;
    let mut after_quiet = 0;
    for date in &candidate.scheduled_dates {
        let Some(before) = baseline.get(date) else {
            continue;
        };
        let after = calendar_day_metrics(&input.rules, &after_roster, *date);
        baseline_usable += before.usable_starts;
        after_usable += after.usable_starts;
        baseline_benched += before.benched_player_games;
        after_benched += after.benched_player_games;
        if quiet_dates.contains(date) {
            baseline_quiet += before.usable_starts;
            after_quiet += after.usable_starts;
        }
    }
    let added_usable = after_usable.saturating_sub(baseline_usable) as f64;
    let added_benched = after_benched.saturating_sub(baseline_benched) as f64;
    let added_quiet = after_quiet.saturating_sub(baseline_quiet) as f64;
    let capture_rate = added_usable / candidate.scheduled_dates.len().max(1) as f64;
    capture_rate * 18.0 + added_quiet * 0.12 - added_benched * 0.35
}

fn evaluate_calendar_weeks(
    input: &FantasyDraftSimulationInput,
    roster: &[FantasyDraftCalendarPlayerInput],
) -> Vec<FantasyDraftSimulationWeekRow> {
    evaluate_calendar_rows(input, roster, input.calendar.iter())
}

fn evaluate_calendar_rows<'a>(
    input: &FantasyDraftSimulationInput,
    roster: &[FantasyDraftCalendarPlayerInput],
    calendar: impl Iterator<Item = &'a FantasyDraftCalendarDateInput>,
) -> Vec<FantasyDraftSimulationWeekRow> {
    let mut weeks = BTreeMap::<NaiveDate, FantasyDraftSimulationWeekRow>::new();
    for calendar_date in calendar {
        let week_start = calendar_date.date
            - Duration::days(calendar_date.date.weekday().num_days_from_monday() as i64);
        let week = weeks
            .entry(week_start)
            .or_insert_with(|| FantasyDraftSimulationWeekRow {
                week_start,
                week_end: week_start + Duration::days(6),
                scheduled_player_games: 0,
                usable_starts: 0,
                benched_player_games: 0,
                quiet_slate_starts: 0,
                projected_active_points: 0.0,
                activity_weighted_open_slots: 0.0,
                goalie_start_opportunities: 0,
                goalie_minimum_met: true,
            });
        let daily = calendar_day_metrics(&input.rules, roster, calendar_date.date);
        let scheduled_player_games = roster
            .iter()
            .filter(|player| player.scheduled_dates.contains(&calendar_date.date))
            .count();
        week.scheduled_player_games += scheduled_player_games;
        week.usable_starts += daily.usable_starts;
        week.benched_player_games += daily.benched_player_games;
        week.projected_active_points += daily.projected_active_points;
        week.goalie_start_opportunities += daily.goalie_start_opportunities;
        if calendar_date.quiet_slate {
            week.quiet_slate_starts += daily.usable_starts;
        }
        let teams_playing_fraction =
            (calendar_date.nhl_games.saturating_mul(2).min(32) as f64) / 32.0;
        week.activity_weighted_open_slots += input
            .rules
            .active_slot_count()
            .saturating_sub(daily.usable_starts)
            as f64
            * teams_playing_fraction;
    }
    let mut rows = weeks.into_values().collect::<Vec<_>>();
    for row in &mut rows {
        row.projected_active_points = round_two(row.projected_active_points);
        row.activity_weighted_open_slots = round_two(row.activity_weighted_open_slots);
        row.goalie_minimum_met = row.goalie_start_opportunities >= input.minimum_goalie_appearances;
    }
    rows
}

fn lineup_for_calendar_date(
    rules: &FantasyAssistantRules,
    roster: &[FantasyDraftCalendarPlayerInput],
    date: NaiveDate,
) -> FantasyDailyLineupView {
    build_fantasy_daily_lineup(
        rules.clone(),
        roster
            .iter()
            .map(|player| FantasyLineupPlayerInput {
                player_key: player.player_key.clone(),
                display_name: player.player.clone(),
                nhl_team: player.nhl_team.clone(),
                platform_positions: player.platform_positions.clone(),
                projected_value: player.projected_per_game,
                has_game: player.scheduled_dates.contains(&date),
                status: FantasyPlayerAvailabilityStatus::Healthy,
                locked_slot: None,
                locked: false,
            })
            .collect(),
    )
    .expect("draft simulation validates assistant rules before calendar evaluation")
}

fn select_stress_weeks(
    weeks: &[FantasyDraftSimulationWeekRow],
    limit: usize,
) -> Vec<FantasyDraftSimulationWeekRow> {
    let mut ranked = weeks.to_vec();
    ranked.sort_by(|a, b| {
        (!b.goalie_minimum_met)
            .cmp(&(!a.goalie_minimum_met))
            .then_with(|| {
                b.activity_weighted_open_slots
                    .total_cmp(&a.activity_weighted_open_slots)
            })
            .then_with(|| b.benched_player_games.cmp(&a.benched_player_games))
            .then_with(|| a.week_start.cmp(&b.week_start))
    });
    ranked.truncate(limit);
    ranked.sort_by_key(|week| week.week_start);
    ranked
}

fn build_replacement_scenarios<'a>(
    input: &FantasyDraftSimulationInput,
    roster: &[FantasyDraftCalendarPlayerInput],
    available: impl Iterator<Item = &'a FantasyDraftSimulationCandidateInput>,
    stress_weeks: &[FantasyDraftSimulationWeekRow],
) -> Vec<FantasyDraftReplacementScenarioRow> {
    let mut available = available.collect::<Vec<_>>();
    available.sort_by(|a, b| {
        b.candidate
            .draft_value
            .total_cmp(&a.candidate.draft_value)
            .then_with(|| market_order(a).cmp(&market_order(b)))
    });
    available.truncate(DRAFT_REPLACEMENT_POOL_LIMIT);
    let mut scenarios = Vec::new();
    for stress in stress_weeks {
        let baseline = evaluate_calendar_week(input, roster, stress.week_start);
        let injured = roster
            .iter()
            .map(|player| {
                let reduced = roster
                    .iter()
                    .filter(|current| current.player_key != player.player_key)
                    .cloned()
                    .collect::<Vec<_>>();
                let week = evaluate_calendar_week(input, &reduced, stress.week_start);
                (player, reduced, week)
            })
            .max_by(|(a_player, _, a), (b_player, _, b)| {
                let a_loss = baseline.projected_active_points - a.projected_active_points;
                let b_loss = baseline.projected_active_points - b.projected_active_points;
                a_loss
                    .total_cmp(&b_loss)
                    .then_with(|| {
                        baseline
                            .usable_starts
                            .saturating_sub(a.usable_starts)
                            .cmp(&baseline.usable_starts.saturating_sub(b.usable_starts))
                    })
                    .then_with(|| b_player.player_key.cmp(&a_player.player_key))
            });
        let Some((injured, reduced, without)) = injured else {
            continue;
        };
        let week_end = stress.week_start + Duration::days(6);
        let mut weekly_available = available
            .iter()
            .copied()
            .filter(|candidate| {
                candidate
                    .scheduled_dates
                    .range(stress.week_start..=week_end)
                    .next()
                    .is_some()
            })
            .collect::<Vec<_>>();
        weekly_available.sort_by(|a, b| {
            let weekly_value = |candidate: &FantasyDraftSimulationCandidateInput| {
                candidate
                    .scheduled_dates
                    .range(stress.week_start..=week_end)
                    .count() as f64
                    * candidate.projected_per_game
            };
            weekly_value(b)
                .total_cmp(&weekly_value(a))
                .then_with(|| b.candidate.draft_value.total_cmp(&a.candidate.draft_value))
        });
        weekly_available.truncate(DRAFT_REPLACEMENT_WEEK_LIMIT);
        let mut coverage_by_positions = BTreeMap::<String, bool>::new();
        let replacement = weekly_available
            .iter()
            .filter_map(|candidate| {
                let mut replaced = reduced.clone();
                replaced.push(calendar_player(candidate));
                let mut position_key = candidate
                    .candidate
                    .platform_positions
                    .iter()
                    .map(|position| position.abbreviation())
                    .collect::<Vec<_>>();
                position_key.sort_unstable();
                let position_key = position_key.join("/");
                let covers = *coverage_by_positions
                    .entry(position_key)
                    .or_insert_with(|| roster_covers_active_slots(&input.rules, &replaced));
                covers.then(|| {
                    let week = evaluate_calendar_week(input, &replaced, stress.week_start);
                    (*candidate, week)
                })
            })
            .max_by(|(a_candidate, a), (b_candidate, b)| {
                a.goalie_minimum_met
                    .cmp(&b.goalie_minimum_met)
                    .then_with(|| {
                        a.projected_active_points
                            .total_cmp(&b.projected_active_points)
                    })
                    .then_with(|| a.usable_starts.cmp(&b.usable_starts))
                    .then_with(|| {
                        a_candidate
                            .candidate
                            .draft_value
                            .total_cmp(&b_candidate.candidate.draft_value)
                    })
            });
        let Some((replacement, with)) = replacement else {
            continue;
        };
        scenarios.push(FantasyDraftReplacementScenarioRow {
            week_start: stress.week_start,
            injured_player_key: injured.player_key.clone(),
            injured_player: injured.player.clone(),
            injured_positions: injured.platform_positions.clone(),
            replacement_player_key: replacement.candidate.player_key.clone(),
            replacement_player: replacement.candidate.player.clone(),
            replacement_team: replacement.candidate.nhl_team.clone(),
            replacement_positions: replacement.candidate.platform_positions.clone(),
            replacement_market_rank: replacement.market_rank,
            usable_starts_without_replacement: without.usable_starts,
            usable_starts_with_replacement: with.usable_starts,
            projected_points_without_replacement: without.projected_active_points,
            projected_points_with_replacement: with.projected_active_points,
            goalie_minimum_met_with_replacement: with.goalie_minimum_met,
        });
    }
    scenarios
}

fn evaluate_calendar_week(
    input: &FantasyDraftSimulationInput,
    roster: &[FantasyDraftCalendarPlayerInput],
    week_start: NaiveDate,
) -> FantasyDraftSimulationWeekRow {
    let week_end = week_start + Duration::days(6);
    evaluate_calendar_rows(
        input,
        roster,
        input
            .calendar
            .iter()
            .filter(|date| (week_start..=week_end).contains(&date.date)),
    )
    .into_iter()
    .find(|week| week.week_start == week_start)
    .unwrap_or(FantasyDraftSimulationWeekRow {
        week_start,
        week_end: week_start + Duration::days(6),
        scheduled_player_games: 0,
        usable_starts: 0,
        benched_player_games: 0,
        quiet_slate_starts: 0,
        projected_active_points: 0.0,
        activity_weighted_open_slots: 0.0,
        goalie_start_opportunities: 0,
        goalie_minimum_met: input.minimum_goalie_appearances == 0,
    })
}

fn roster_covers_active_slots(
    rules: &FantasyAssistantRules,
    roster: &[FantasyDraftCalendarPlayerInput],
) -> bool {
    let date = NaiveDate::from_ymd_opt(2000, 1, 1).expect("valid sentinel date");
    let mut all_play = roster.to_vec();
    for player in &mut all_play {
        player.scheduled_dates.insert(date);
    }
    lineup_for_calendar_date(rules, &all_play, date)
        .missing_active_slots
        .is_empty()
}

fn round_two(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn market_availability_value(
    market_rank: Option<usize>,
    overall_pick: usize,
    next_user_pick: Option<usize>,
    market_rank_buffer: usize,
) -> f64 {
    let Some(rank) = market_rank else {
        return 0.0;
    };
    if rank <= overall_pick {
        return 16.0;
    }
    let Some(next_pick) = next_user_pick else {
        return 0.0;
    };
    let danger_line = next_pick.saturating_add(market_rank_buffer);
    if rank <= danger_line {
        12.0
    } else {
        -((rank - danger_line).min(40) as f64 * 0.8)
    }
}

fn consume_open_slot(
    open_slots: &mut Vec<FantasyActiveSlot>,
    positions: &[Position],
) -> Option<FantasyActiveSlotKind> {
    let index = open_slots
        .iter()
        .position(|slot| {
            slot.kind != FantasyActiveSlotKind::Utility && slot.kind.accepts(positions)
        })
        .or_else(|| {
            open_slots
                .iter()
                .position(|slot| slot.kind.accepts(positions))
        })?;
    Some(open_slots.remove(index).kind)
}

pub fn build_fantasy_draft_board(
    scoring_scheme: impl Into<String>,
    scoring_season: impl Into<String>,
    open_slots: Vec<FantasyActiveSlot>,
    candidates: Vec<FantasyDraftCandidateInput>,
    taken_import: FantasyTakenImportView,
    top: usize,
) -> Result<FantasyDraftBoardView, String> {
    let taken = taken_import
        .matched_player_keys
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut warnings = Vec::new();
    if taken_import.ambiguous > 0 || taken_import.unresolved > 0 {
        warnings.push(format!(
            "{} ambiguous and {} unresolved taken-player row(s) remain available until resolved",
            taken_import.ambiguous, taken_import.unresolved
        ));
    }

    let available_players = candidates
        .iter()
        .filter(|candidate| !taken.contains(&candidate.player_key))
        .count();
    let excluded_taken_players = candidates.len().saturating_sub(available_players);
    let mut rows = candidates
        .into_iter()
        .filter(|candidate| !taken.contains(&candidate.player_key))
        .map(|candidate| rank_draft_candidate(candidate, &open_slots))
        .collect::<Result<Vec<_>, _>>()?;
    rows.sort_by(|a, b| {
        b.draft_value
            .total_cmp(&a.draft_value)
            .then_with(|| {
                b.components
                    .league_scored_quality
                    .total_cmp(&a.components.league_scored_quality)
            })
            .then_with(|| a.player_key.cmp(&b.player_key))
    });
    for (index, row) in rows.iter_mut().enumerate() {
        row.rank = index + 1;
    }

    let slot_kinds = [
        FantasyActiveSlotKind::Center,
        FantasyActiveSlotKind::LeftWing,
        FantasyActiveSlotKind::RightWing,
        FantasyActiveSlotKind::Defense,
        FantasyActiveSlotKind::Goalie,
        FantasyActiveSlotKind::Utility,
    ];
    let position_leaders = slot_kinds
        .into_iter()
        .filter_map(|slot_kind| {
            rows.iter()
                .find(|row| slot_kind.accepts(&row.platform_positions))
                .map(|row| FantasyDraftPositionLeader {
                    slot_kind,
                    player_key: row.player_key.clone(),
                    player: row.player.clone(),
                    draft_value: row.draft_value,
                })
        })
        .collect();
    let fallback_pick = rows.get(1).cloned();
    rows.truncate(top.max(1));

    Ok(FantasyDraftBoardView {
        schema: FANTASY_DRAFT_BOARD_SCHEMA.to_owned(),
        scoring_scheme: scoring_scheme.into(),
        scoring_season: scoring_season.into(),
        open_slots,
        available_players,
        excluded_taken_players,
        rows,
        position_leaders,
        fallback_pick,
        taken_import,
        eligibility_import: None,
        warnings,
    })
}

fn rank_draft_candidate(
    candidate: FantasyDraftCandidateInput,
    open_slots: &[FantasyActiveSlot],
) -> Result<FantasyDraftCandidateRow, String> {
    for (label, value) in [
        ("league_scored_quality", candidate.league_scored_quality),
        ("replacement_level", candidate.replacement_level),
        (
            "incremental_usable_starts",
            candidate.incremental_usable_starts,
        ),
        ("quiet_slate_games", candidate.quiet_slate_games),
        ("schedule_collision_rate", candidate.schedule_collision_rate),
        (
            "playoff_incremental_usable_starts",
            candidate.playoff_incremental_usable_starts,
        ),
        (
            "playoff_usable_value_delta",
            candidate.playoff_usable_value_delta,
        ),
        ("risk_penalty", candidate.risk_penalty),
    ] {
        if !value.is_finite() {
            return Err(format!("{} has non-finite {label}", candidate.player));
        }
    }
    if !(0.0..=1.0).contains(&candidate.schedule_collision_rate) {
        return Err(format!(
            "{} schedule_collision_rate must be between 0 and 1",
            candidate.player
        ));
    }

    let best_open_slot = open_slots
        .iter()
        .find(|slot| slot.kind.accepts(&candidate.platform_positions))
        .map(|slot| slot.kind);
    let fills_open_starter = best_open_slot.is_some();
    let starter_gap_value = if fills_open_starter { 12.0 } else { 0.0 };
    let positional_scarcity =
        (candidate.league_scored_quality - candidate.replacement_level).max(0.0) * 0.12;
    let distinct_positions =
        candidate
            .platform_positions
            .iter()
            .copied()
            .fold(Vec::new(), |mut positions, position| {
                if !positions.contains(&position) {
                    positions.push(position);
                }
                positions
            });
    let multi_position_flexibility = distinct_positions.len().saturating_sub(1) as f64 * 2.0;
    let incremental_usable_starts = candidate.incremental_usable_starts * 0.25;
    let quiet_slate_value = candidate.quiet_slate_games * 0.75;
    let schedule_diversity = (1.0 - candidate.schedule_collision_rate) * 4.0;
    let collision_cost = candidate.schedule_collision_rate * 6.0;
    let playoff_fit_value = (candidate.playoff_incremental_usable_starts * 1.5
        + candidate.playoff_usable_value_delta * 0.25)
        .clamp(-8.0, 12.0);
    let risk_penalty = candidate.risk_penalty.max(0.0);
    let components = FantasyDraftValueComponents {
        league_scored_quality: candidate.league_scored_quality,
        starter_gap_value,
        positional_scarcity,
        multi_position_flexibility,
        incremental_usable_starts,
        quiet_slate_value,
        schedule_diversity,
        collision_cost,
        playoff_fit_value,
        risk_penalty,
    };
    let draft_value = components.league_scored_quality
        + components.starter_gap_value
        + components.positional_scarcity
        + components.multi_position_flexibility
        + components.incremental_usable_starts
        + components.quiet_slate_value
        + components.schedule_diversity
        + components.playoff_fit_value
        - components.collision_cost
        - components.risk_penalty;
    let mut reasons = vec![format!(
        "league-scored quality {:.1}",
        candidate.league_scored_quality
    )];
    if let Some(slot) = best_open_slot {
        reasons.push(format!("fills open {} starter slot", slot.label()));
    }
    if distinct_positions.len() > 1 {
        reasons.push(format!("{}-position eligibility", distinct_positions.len()));
    }
    if candidate.quiet_slate_games > 0.0 {
        reasons.push(format!(
            "{:.1} quiet-slate games",
            candidate.quiet_slate_games
        ));
    }
    reasons.push(format!(
        "{:.0}% exact-date roster collision",
        candidate.schedule_collision_rate * 100.0
    ));
    if candidate.playoff_incremental_usable_starts != 0.0
        || candidate.playoff_usable_value_delta != 0.0
    {
        reasons.push(format!(
            "playoff fit {:+.1} usable starts / {:+.1} active value",
            candidate.playoff_incremental_usable_starts, candidate.playoff_usable_value_delta
        ));
    }

    Ok(FantasyDraftCandidateRow {
        rank: 0,
        player_key: candidate.player_key,
        player: candidate.player,
        nhl_team: candidate.nhl_team,
        platform_positions: distinct_positions,
        draft_value,
        fills_open_starter,
        best_open_slot,
        components,
        reasons,
    })
}

/// Parse pasted newline text or a CSV with a common player-name column, then
/// reconcile exact normalized names and aliases without silently excluding an
/// ambiguous or unknown player.
pub fn import_fantasy_taken_players(
    input: &str,
    identities: &[FantasyDraftIdentityInput],
) -> Result<FantasyTakenImportView, String> {
    let supplied = parse_taken_names(input)?;
    let mut identity_index = BTreeMap::<String, BTreeSet<usize>>::new();
    for (index, identity) in identities.iter().enumerate() {
        for name in std::iter::once(&identity.display_name).chain(identity.aliases.iter()) {
            let normalized = normalize_name(name);
            if !normalized.is_empty() {
                identity_index.entry(normalized).or_default().insert(index);
            }
        }
    }

    let mut matched_keys = BTreeSet::new();
    let mut seen_supplied = BTreeSet::new();
    let mut rows = Vec::with_capacity(supplied.len());
    for (row_number, supplied_name) in supplied {
        let normalized = normalize_name(&supplied_name);
        let (status, matched_index, candidates, message) = if normalized.is_empty() {
            (
                FantasyTakenResolutionStatus::Empty,
                None,
                Vec::new(),
                Some("player name is empty".to_owned()),
            )
        } else if !seen_supplied.insert(normalized.clone()) {
            (
                FantasyTakenResolutionStatus::Duplicate,
                None,
                Vec::new(),
                Some("duplicate taken-player row".to_owned()),
            )
        } else {
            match identity_index.get(&normalized) {
                Some(matches) if matches.len() == 1 => {
                    let index = *matches.iter().next().expect("one identity match");
                    let key = identities[index].player_key.clone();
                    if matched_keys.insert(key) {
                        (
                            FantasyTakenResolutionStatus::Matched,
                            Some(index),
                            Vec::new(),
                            None,
                        )
                    } else {
                        (
                            FantasyTakenResolutionStatus::Duplicate,
                            None,
                            Vec::new(),
                            Some("alias duplicates an already matched player".to_owned()),
                        )
                    }
                }
                Some(matches) => (
                    FantasyTakenResolutionStatus::Ambiguous,
                    None,
                    matches
                        .iter()
                        .map(|index| identities[*index].display_name.clone())
                        .collect(),
                    Some("name matches multiple canonical players".to_owned()),
                ),
                None => (
                    FantasyTakenResolutionStatus::Unresolved,
                    None,
                    Vec::new(),
                    Some("name did not match the current player pool".to_owned()),
                ),
            }
        };
        let matched = matched_index.map(|index| &identities[index]);
        rows.push(FantasyTakenPlayerRow {
            row_number,
            supplied_name,
            normalized_name: (!normalized.is_empty()).then_some(normalized),
            matched_player_key: matched.map(|identity| identity.player_key.clone()),
            matched_player: matched.map(|identity| identity.display_name.clone()),
            status,
            candidates,
            message,
        });
    }

    Ok(FantasyTakenImportView {
        schema: FANTASY_TAKEN_IMPORT_SCHEMA.to_owned(),
        matched_player_keys: matched_keys.into_iter().collect(),
        matched: count_taken_status(&rows, FantasyTakenResolutionStatus::Matched),
        duplicates: count_taken_status(&rows, FantasyTakenResolutionStatus::Duplicate),
        ambiguous: count_taken_status(&rows, FantasyTakenResolutionStatus::Ambiguous),
        unresolved: count_taken_status(&rows, FantasyTakenResolutionStatus::Unresolved),
        empty: count_taken_status(&rows, FantasyTakenResolutionStatus::Empty),
        rows,
    })
}

fn count_taken_status(
    rows: &[FantasyTakenPlayerRow],
    status: FantasyTakenResolutionStatus,
) -> usize {
    rows.iter().filter(|row| row.status == status).count()
}

fn parse_taken_names(input: &str) -> Result<Vec<(u32, String)>, String> {
    let first_nonempty = input
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    let header_cells = csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(Cursor::new(first_nonempty.as_bytes()))
        .records()
        .next()
        .transpose()
        .map_err(|error| format!("invalid taken-player header: {error}"))?
        .unwrap_or_default();
    let player_column = header_cells.iter().position(is_player_name_header);
    if let Some(player_column) = player_column {
        let mut reader = csv::ReaderBuilder::new()
            .flexible(true)
            .from_reader(Cursor::new(input));
        return reader
            .records()
            .enumerate()
            .map(|(index, record)| {
                let record =
                    record.map_err(|error| format!("invalid taken-player CSV: {error}"))?;
                Ok((
                    (index + 2) as u32,
                    record.get(player_column).unwrap_or("").trim().to_owned(),
                ))
            })
            .collect();
    }
    Ok(input
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(index, line)| ((index + 1) as u32, line.trim().to_owned()))
        .collect())
}

fn is_player_name_header(value: &str) -> bool {
    matches!(
        normalize_name(value).as_str(),
        "player" | "player name" | "name" | "full name"
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyActiveSlotKind {
    Center,
    LeftWing,
    RightWing,
    Defense,
    Utility,
    Goalie,
}

impl FantasyActiveSlotKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Center => "C",
            Self::LeftWing => "LW",
            Self::RightWing => "RW",
            Self::Defense => "D",
            Self::Utility => "UTIL",
            Self::Goalie => "G",
        }
    }

    pub fn accepts(self, positions: &[Position]) -> bool {
        positions.iter().copied().any(|position| match self {
            Self::Center => position == Position::Center,
            Self::LeftWing => position == Position::LeftWing,
            Self::RightWing => position == Position::RightWing,
            Self::Defense => position == Position::Defense,
            Self::Utility => position != Position::Goalie,
            Self::Goalie => position == Position::Goalie,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyAssistantRules {
    pub schema: String,
    pub active_slots: BTreeMap<FantasyActiveSlotKind, u8>,
    pub bench_slots: u8,
    pub ir_slots: u8,
    pub ir_plus_slots: u8,
    pub weekly_acquisition_limit: u8,
    #[serde(default = "default_injury_pickup_reserve")]
    pub injury_pickup_reserve: u8,
    #[serde(default = "default_injury_reserve_release_weekday")]
    pub injury_reserve_release_weekday: u8,
    pub waiver_days: u8,
    pub waiver_claim_counts_as_acquisition: bool,
    #[serde(default = "default_free_agent_same_day")]
    pub free_agent_same_day: bool,
    pub timezone: String,
    pub morning_time: String,
    /// Monday starting the league's first fantasy playoff round.
    #[serde(default)]
    pub playoff_start: Option<NaiveDate>,
    #[serde(default = "default_playoff_rounds")]
    pub playoff_rounds: u8,
}

impl FantasyAssistantRules {
    pub fn configured_2026() -> Self {
        Self {
            schema: FANTASY_ASSISTANT_RULES_SCHEMA.to_owned(),
            active_slots: BTreeMap::from([
                (FantasyActiveSlotKind::Center, 2),
                (FantasyActiveSlotKind::LeftWing, 2),
                (FantasyActiveSlotKind::RightWing, 2),
                (FantasyActiveSlotKind::Defense, 3),
                (FantasyActiveSlotKind::Utility, 1),
                (FantasyActiveSlotKind::Goalie, 2),
            ]),
            bench_slots: 4,
            ir_slots: 2,
            ir_plus_slots: 2,
            weekly_acquisition_limit: 4,
            injury_pickup_reserve: default_injury_pickup_reserve(),
            injury_reserve_release_weekday: default_injury_reserve_release_weekday(),
            waiver_days: 2,
            waiver_claim_counts_as_acquisition: true,
            free_agent_same_day: default_free_agent_same_day(),
            timezone: "America/Los_Angeles".to_owned(),
            morning_time: "07:00".to_owned(),
            playoff_start: None,
            playoff_rounds: default_playoff_rounds(),
        }
    }

    pub fn active_slot_count(&self) -> usize {
        self.active_slots
            .values()
            .map(|count| *count as usize)
            .sum()
    }

    pub fn standard_roster_capacity(&self) -> usize {
        self.active_slot_count() + self.bench_slots as usize
    }

    pub fn total_capacity_with_reserve(&self) -> usize {
        self.standard_roster_capacity() + self.ir_slots as usize + self.ir_plus_slots as usize
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != FANTASY_ASSISTANT_RULES_SCHEMA {
            return Err(format!(
                "unsupported fantasy assistant rules schema '{}'",
                self.schema
            ));
        }
        if self.active_slot_count() == 0 {
            return Err("fantasy assistant rules require at least one active slot".to_owned());
        }
        if self.active_slot_count() > MAX_ACTIVE_ASSIGNMENTS {
            return Err(format!(
                "fantasy assistant rules support at most {MAX_ACTIVE_ASSIGNMENTS} active slots"
            ));
        }
        if self.weekly_acquisition_limit == 0 {
            return Err("weekly acquisition limit must be at least one".to_owned());
        }
        if self.injury_pickup_reserve > self.weekly_acquisition_limit {
            return Err("injury pickup reserve cannot exceed the weekly limit".to_owned());
        }
        if self.injury_reserve_release_weekday > 6 {
            return Err("injury reserve release weekday must be between 0 and 6".to_owned());
        }
        if self.timezone.trim().is_empty() || self.morning_time.trim().is_empty() {
            return Err("timezone and morning time are required".to_owned());
        }
        if !(1..=4).contains(&self.playoff_rounds) {
            return Err("fantasy playoff rounds must be between one and four".to_owned());
        }
        if self
            .playoff_start
            .is_some_and(|date| date.weekday() != chrono::Weekday::Mon)
        {
            return Err("fantasy playoff start must be a Monday".to_owned());
        }
        Ok(())
    }

    /// Expands configured slot counts into an ordered active lineup.
    pub fn expanded_active_slots(&self) -> Vec<FantasyActiveSlot> {
        let order = [
            FantasyActiveSlotKind::Center,
            FantasyActiveSlotKind::LeftWing,
            FantasyActiveSlotKind::RightWing,
            FantasyActiveSlotKind::Defense,
            FantasyActiveSlotKind::Utility,
            FantasyActiveSlotKind::Goalie,
        ];
        order
            .into_iter()
            .flat_map(|kind| {
                (1..=self.active_slots.get(&kind).copied().unwrap_or(0)).map(move |number| {
                    FantasyActiveSlot {
                        slot_id: format!("{}{number}", kind.label()),
                        kind,
                    }
                })
            })
            .collect()
    }
}

const fn default_injury_pickup_reserve() -> u8 {
    1
}

const fn default_injury_reserve_release_weekday() -> u8 {
    5
}

const fn default_free_agent_same_day() -> bool {
    true
}

const fn default_playoff_rounds() -> u8 {
    3
}

impl Default for FantasyAssistantRules {
    fn default() -> Self {
        Self::configured_2026()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyPlayerAvailabilityStatus {
    Healthy,
    DayToDay,
    GameTimeDecision,
    Out,
    InjuredReserve,
    LongTermInjuredReserve,
    Suspended,
    Personal,
    Unknown,
}

impl FantasyPlayerAvailabilityStatus {
    fn strict_ir_eligible(self) -> bool {
        matches!(self, Self::InjuredReserve | Self::LongTermInjuredReserve)
    }

    fn ir_plus_eligible(self) -> bool {
        matches!(
            self,
            Self::DayToDay
                | Self::GameTimeDecision
                | Self::Out
                | Self::InjuredReserve
                | Self::LongTermInjuredReserve
        )
    }

    /// Indicates whether the availability status is eligible for planning.
    pub fn expected_available(self) -> bool {
        matches!(self, Self::Healthy)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyObservationConfidence {
    Confirmed,
    Reported,
    Estimated,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyObservationFreshness {
    Fresh,
    Stale,
    FutureDated,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyStatusObservation {
    pub player_key: String,
    pub status: FantasyPlayerAvailabilityStatus,
    pub source: String,
    pub source_url: Option<String>,
    pub observed_at: DateTime<Utc>,
    pub fetched_at: DateTime<Utc>,
    pub confidence: FantasyObservationConfidence,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyResolvedPlayerStatus {
    pub player_key: String,
    pub reported_status: FantasyPlayerAvailabilityStatus,
    /// Status safe to consume in lineup optimization. Stale, future, and
    /// missing evidence resolve to Unknown.
    pub effective_status: FantasyPlayerAvailabilityStatus,
    pub freshness: FantasyObservationFreshness,
    pub confidence: FantasyObservationConfidence,
    pub source: Option<String>,
    pub source_url: Option<String>,
    pub observed_at: Option<DateTime<Utc>>,
    pub age_minutes: Option<i64>,
    pub requires_pregame_refresh: bool,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyInjuryPlanView {
    pub schema: String,
    pub date: NaiveDate,
    pub lineup: FantasyDailyLineupView,
    pub statuses: Vec<FantasyResolvedPlayerStatus>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FantasyMorningActionKind {
    MoveToIr,
    MoveToIrPlus,
    RefreshStatus,
    Start,
    RefreshGoalie,
    StartGoalie,
    BenchGoalie,
    GoalieLocked,
    GoalieStreamReview,
    GoalieFallback,
    PickupReview,
    SleeperWatch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyMorningAction {
    pub priority: u8,
    pub kind: FantasyMorningActionKind,
    pub player_key: Option<String>,
    pub player: Option<String>,
    pub message: String,
    pub conditional: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyMorningBriefingView {
    pub schema: String,
    pub date: NaiveDate,
    pub generated_at: DateTime<Utc>,
    /// The instant used for freshness, lock, waiver, and recommendation decisions.
    pub evaluated_at: DateTime<Utc>,
    pub timezone: String,
    pub injury_plan: FantasyInjuryPlanView,
    pub goalie_plan: Option<FantasyGoaliePlanView>,
    pub budget: FantasyWeekBudgetView,
    pub pickup_plan: Option<FantasyWeeklyPickupView>,
    pub sleeper_plan: Option<FantasySleeperBoardView>,
    pub next_goalie_refresh_utc: Option<DateTime<Utc>>,
    pub next_goalie_safety_check_utc: Option<DateTime<Utc>>,
    pub next_goalie_lock_utc: Option<DateTime<Utc>>,
    pub goalie_refreshes_due_now: usize,
    pub goalie_safety_checks_due_now: usize,
    pub actions: Vec<FantasyMorningAction>,
    /// Hash of decision-bearing fields only. It deliberately excludes
    /// `generated_at`, status ages, and warning prose.
    pub material_fingerprint: String,
    pub suppressed_unchanged: bool,
    pub warnings: Vec<String>,
}

#[allow(clippy::too_many_arguments)]
pub fn build_fantasy_morning_briefing(
    generated_at: DateTime<Utc>,
    evaluated_at: DateTime<Utc>,
    timezone: impl Into<String>,
    injury_plan: FantasyInjuryPlanView,
    goalie_plan: Option<FantasyGoaliePlanView>,
    budget: FantasyWeekBudgetView,
    pickup_plan: Option<FantasyWeeklyPickupView>,
    sleeper_plan: Option<FantasySleeperBoardView>,
) -> FantasyMorningBriefingView {
    let timezone = timezone.into();
    let mut actions = Vec::new();
    let mut goalie_stream_primary = None::<(String, String)>;
    for row in &injury_plan.lineup.injured_reserve {
        actions.push(FantasyMorningAction {
            priority: 10,
            kind: FantasyMorningActionKind::MoveToIr,
            player_key: Some(row.player_key.clone()),
            player: Some(row.player.clone()),
            message: format!("Move {} to {}", row.player, row.reserve_slot),
            conditional: false,
        });
    }
    for row in &injury_plan.lineup.injured_reserve_plus {
        actions.push(FantasyMorningAction {
            priority: 20,
            kind: FantasyMorningActionKind::MoveToIrPlus,
            player_key: Some(row.player_key.clone()),
            player: Some(row.player.clone()),
            message: format!("Move {} to {}", row.player, row.reserve_slot),
            conditional: false,
        });
    }
    for status in injury_plan
        .statuses
        .iter()
        .filter(|status| status.requires_pregame_refresh)
    {
        actions.push(FantasyMorningAction {
            priority: 30,
            kind: FantasyMorningActionKind::RefreshStatus,
            player_key: Some(status.player_key.clone()),
            player: None,
            message: format!(
                "Refresh availability for {} before lineup lock",
                status.player_key
            ),
            conditional: true,
        });
    }
    if let Some(plan) = &goalie_plan {
        for row in plan.rows.iter().filter(|row| row.date == injury_plan.date) {
            if row.evidence.effective_state.is_confirmed()
                && row
                    .refresh_deadline_utc
                    .is_some_and(|deadline| deadline <= evaluated_at)
                && row.game_start_utc.is_some_and(|start| start > evaluated_at)
            {
                actions.push(FantasyMorningAction {
                    priority: 24,
                    kind: FantasyMorningActionKind::RefreshGoalie,
                    player_key: Some(row.player_key.clone()),
                    player: Some(row.player.clone()),
                    message: format!(
                        "Final safety check now: verify {} is still {:?} before the {} lock",
                        row.player,
                        row.evidence.effective_state,
                        row.game_start_utc
                            .expect("future game start checked")
                            .to_rfc3339()
                    ),
                    conditional: true,
                });
            }
            match (row.evidence.effective_state, row.action) {
                (_, FantasyGoaliePlanAction::Locked) => {
                    actions.push(FantasyMorningAction {
                        priority: 37,
                        kind: FantasyMorningActionKind::GoalieLocked,
                        player_key: Some(row.player_key.clone()),
                        player: Some(row.player.clone()),
                        message: format!(
                            "{} vs {} is locked; no lineup change is available",
                            row.player, row.opponent
                        ),
                        conditional: false,
                    });
                }
                (FantasyGoalieStartState::ConfirmedStarting, FantasyGoaliePlanAction::Start) => {
                    actions.push(FantasyMorningAction {
                        priority: 35,
                        kind: FantasyMorningActionKind::StartGoalie,
                        player_key: Some(row.player_key.clone()),
                        player: Some(row.player.clone()),
                        message: format!(
                            "Confirmed today: start {} vs {} in a goalie slot",
                            row.player, row.opponent
                        ),
                        conditional: false,
                    });
                }
                (FantasyGoalieStartState::ConfirmedBackup, _)
                | (FantasyGoalieStartState::ReportedBackup, _) => {
                    actions.push(FantasyMorningAction {
                        priority: 36,
                        kind: FantasyMorningActionKind::BenchGoalie,
                        player_key: Some(row.player_key.clone()),
                        player: Some(row.player.clone()),
                        message: format!(
                            "Do not start {} vs {}: current evidence says backup",
                            row.player, row.opponent
                        ),
                        conditional: row.evidence.effective_state
                            != FantasyGoalieStartState::ConfirmedBackup,
                    });
                }
                _ => {
                    let timing = match row.refresh_urgency {
                        FantasyGoalieRefreshUrgency::RefreshNow => "check now",
                        FantasyGoalieRefreshUrgency::RefreshSoon => "refresh within three hours",
                        FantasyGoalieRefreshUrgency::CheckLater => "check again closer to lock",
                        FantasyGoalieRefreshUrgency::Locked => "game locked",
                    };
                    actions.push(FantasyMorningAction {
                        priority: 25,
                        kind: FantasyMorningActionKind::RefreshGoalie,
                        player_key: Some(row.player_key.clone()),
                        player: Some(row.player.clone()),
                        message: format!(
                            "Refresh today's starter evidence for {} vs {}: {} ({:?}, {:.0}% workload probability; lock {})",
                            row.player,
                            row.opponent,
                            timing,
                            row.evidence.effective_state,
                            row.start_probability * 100.0,
                            row.game_start_utc
                                .map(|time| time.to_rfc3339())
                                .unwrap_or_else(|| "time unavailable".to_owned())
                        ),
                        conditional: true,
                    });
                }
            }
        }
        let mut today_streams = plan
            .stream_candidates
            .iter()
            .filter(|candidate| {
                candidate.acquisition_eligible
                    && candidate.game_dates.contains(&injury_plan.date)
                    && candidate.expected_appearance_gain > 0.0
                    && candidate
                        .next_game_start_utc
                        .is_none_or(|start| start > evaluated_at)
            })
            .collect::<Vec<_>>();
        today_streams.sort_by(|a, b| {
            b.confirmed_start_dates
                .contains(&injury_plan.date)
                .cmp(&a.confirmed_start_dates.contains(&injury_plan.date))
                .then_with(|| {
                    b.reported_or_estimated_start_dates
                        .contains(&injury_plan.date)
                        .cmp(
                            &a.reported_or_estimated_start_dates
                                .contains(&injury_plan.date),
                        )
                })
                .then_with(|| {
                    b.expected_appearance_gain
                        .total_cmp(&a.expected_appearance_gain)
                })
                .then_with(|| a.player_key.cmp(&b.player_key))
        });
        let mut today_streams = today_streams.into_iter();
        if let Some(primary) = today_streams
            .next()
            .filter(|candidate| plan.minimum_at_risk || candidate.expected_appearance_gain >= 0.75)
        {
            goalie_stream_primary = Some((primary.player_key.clone(), primary.player.clone()));
            let mut message = if primary.confirmed_start_dates.contains(&injury_plan.date)
                && primary
                    .next_safety_check_utc
                    .is_some_and(|check| check <= evaluated_at)
            {
                format!(
                    "Final verification due now: confirm {} remains the starter, then add if still free (+{:.2} expected usable starts)",
                    primary.player, primary.expected_appearance_gain
                )
            } else if primary.confirmed_start_dates.contains(&injury_plan.date) {
                format!(
                    "Fresh confirmed goalie stream: add {} if still free (+{:.2} expected usable starts)",
                    primary.player, primary.expected_appearance_gain
                )
            } else {
                format!(
                    "Conditional goalie stream: add {} only after a same-day start confirmation (+{:.2} expected usable starts)",
                    primary.player, primary.expected_appearance_gain
                )
            };
            if budget.proactive_acquisitions_remaining == 1 {
                message.push_str("; this uses the final proactive acquisition");
            }
            append_goalie_stream_pairing(&mut message, &primary.player_key, pickup_plan.as_ref());
            actions.push(FantasyMorningAction {
                priority: 45,
                kind: FantasyMorningActionKind::GoalieStreamReview,
                player_key: Some(primary.player_key.clone()),
                player: Some(primary.player.clone()),
                message,
                conditional: true,
            });
            if let Some(fallback) = today_streams.next() {
                let mut message = if fallback.confirmed_start_dates.contains(&injury_plan.date) {
                    format!(
                        "Confirmed fallback if {} is claimed: add {} if still free",
                        primary.player, fallback.player
                    )
                } else {
                    format!(
                        "Conditional fallback if {} is claimed or unconfirmed: recheck {} before lock; do not add without confirmation",
                        primary.player, fallback.player
                    )
                };
                append_goalie_stream_pairing(
                    &mut message,
                    &fallback.player_key,
                    pickup_plan.as_ref(),
                );
                actions.push(FantasyMorningAction {
                    priority: 46,
                    kind: FantasyMorningActionKind::GoalieFallback,
                    player_key: Some(fallback.player_key.clone()),
                    player: Some(fallback.player.clone()),
                    message,
                    conditional: true,
                });
            }
        }
    }
    for row in injury_plan.lineup.active.iter().filter(|row| {
        row.has_game
            && row.status == FantasyPlayerAvailabilityStatus::Healthy
            && (goalie_plan.is_none() || row.slot_kind != FantasyActiveSlotKind::Goalie)
    }) {
        actions.push(FantasyMorningAction {
            priority: 40,
            kind: FantasyMorningActionKind::Start,
            player_key: Some(row.player_key.clone()),
            player: Some(row.player.clone()),
            message: format!("Start {} in {}", row.player, row.slot_id),
            conditional: false,
        });
    }
    let top_pickup = pickup_plan
        .as_ref()
        .and_then(|plan| plan.rows.first())
        .filter(|row| row.projected_value_delta > 0.0 || row.incremental_usable_starts > 0.0);
    let exceptional_reserve_override = pickup_plan.as_ref().is_some_and(|plan| {
        plan.warnings
            .iter()
            .any(|warning| warning.contains("exceptional healthy-roster value"))
    });
    if let Some(row) = top_pickup {
        let duplicates_goalie_stream = goalie_stream_primary
            .as_ref()
            .is_some_and(|(player_key, _)| player_key == &row.add_player_key);
        if !duplicates_goalie_stream {
            let message = if exceptional_reserve_override {
                format!(
                    "Exceptional-value reserve override: after confirming the roster is healthy, add {} and drop {} ({:+.1} usable starts, {:+.2} projected value; final move would be spent)",
                    row.add_player,
                    row.drop_player,
                    row.incremental_usable_starts,
                    row.projected_value_delta
                )
            } else if budget.proactive_acquisitions_remaining == 1 {
                if let Some((_, goalie)) = &goalie_stream_primary {
                    format!(
                        "Alternative to the {} goalie stream—choose only one use of the final proactive acquisition: add {} and drop {} ({:+.1} usable starts, {:+.2} projected value)",
                        goalie,
                        row.add_player,
                        row.drop_player,
                        row.incremental_usable_starts,
                        row.projected_value_delta
                    )
                } else {
                    format!(
                        "After verifying availability, add {} and drop {} ({:+.1} usable starts, {:+.2} projected value; final proactive acquisition)",
                        row.add_player,
                        row.drop_player,
                        row.incremental_usable_starts,
                        row.projected_value_delta
                    )
                }
            } else {
                format!(
                    "After verifying availability, add {} and drop {} ({:+.1} usable starts, {:+.2} projected value; {} adds remain)",
                    row.add_player,
                    row.drop_player,
                    row.incremental_usable_starts,
                    row.projected_value_delta,
                    budget.acquisitions_remaining
                )
            };
            actions.push(FantasyMorningAction {
                priority: 50,
                kind: FantasyMorningActionKind::PickupReview,
                player_key: Some(row.add_player_key.clone()),
                player: Some(row.add_player.clone()),
                message,
                conditional: true,
            });
        }
    } else if budget.can_add && !budget.can_proactively_add {
        actions.push(FantasyMorningAction {
            priority: 50,
            kind: FantasyMorningActionKind::PickupReview,
            player_key: None,
            player: None,
            message: format!(
                "Protect the final {} acquisition(s) for an injury until {}; {} hard-limit move(s) remain",
                budget.injury_reserve_active,
                budget
                    .injury_reserve_releases_on
                    .map(|date| date.to_string())
                    .unwrap_or_else(|| "the reserve window".to_owned()),
                budget.acquisitions_remaining
            ),
            conditional: false,
        });
    } else if budget.can_add && pickup_plan.is_none() {
        actions.push(FantasyMorningAction {
            priority: 50,
            kind: FantasyMorningActionKind::PickupReview,
            player_key: None,
            player: None,
            message: format!(
                "Review weekly pickups ({} of {} adds remain)",
                budget.acquisitions_remaining, budget.acquisition_limit
            ),
            conditional: true,
        });
    }
    if let Some(row) = sleeper_plan
        .as_ref()
        .and_then(|plan| plan.rows.first())
        .filter(|row| row.score >= 15.0)
    {
        let supports_pickup =
            top_pickup.is_some_and(|pickup| pickup.add_player_key == row.player_key);
        actions.push(FantasyMorningAction {
            priority: if supports_pickup { 49 } else { 55 },
            kind: FantasyMorningActionKind::SleeperWatch,
            player_key: Some(row.player_key.clone()),
            player: Some(row.player.clone()),
            message: if supports_pickup {
                format!(
                    "Sleeper evidence supports pickup candidate {} ({:.1} sleeper score)",
                    row.player, row.score
                )
            } else {
                format!(
                    "Watch sleeper {} ({}, {:.1} score): {}",
                    row.player,
                    row.nhl_team,
                    row.score,
                    row.reasons
                        .first()
                        .map(String::as_str)
                        .unwrap_or("rising rates")
                )
            },
            conditional: true,
        });
    }
    actions.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.player_key.cmp(&b.player_key))
            .then_with(|| a.message.cmp(&b.message))
    });

    let mut status_material = injury_plan
        .statuses
        .iter()
        .map(|status| {
            (
                status.player_key.as_str(),
                status.reported_status,
                status.effective_status,
                status.freshness,
                status.confidence,
                status.requires_pregame_refresh,
            )
        })
        .collect::<Vec<_>>();
    status_material.sort_by(|a, b| a.0.cmp(b.0));
    let budget_material = (
        budget.week_start,
        budget.week_end,
        budget.acquisition_limit,
        budget.acquisitions_used,
        budget.acquisitions_remaining,
        budget.can_add,
        budget.injury_reserve_active,
        budget.proactive_acquisitions_remaining,
        budget.can_proactively_add,
        budget.injury_reserve_releases_on,
    );
    let material = serde_json::to_vec(&(
        injury_plan.date,
        &timezone,
        &actions,
        status_material,
        goalie_plan.as_ref().map(|plan| {
            (
                plan.minimum_at_risk,
                plan.minimum_shortfall,
                &plan.rows,
                &plan.stream_candidates,
                &plan.portfolio,
            )
        }),
        &injury_plan.lineup.missing_active_slots,
        injury_plan.lineup.usable_starts,
        budget_material,
    ))
    .expect("morning briefing material fields are serializable");
    let material_fingerprint = format!("{:x}", Sha256::digest(material));
    let mut warnings = injury_plan.warnings.clone();
    if let Some(plan) = &pickup_plan {
        warnings.extend(plan.warnings.iter().cloned());
        if budget.can_add && top_pickup.is_none() {
            warnings.push(
                "No positive legal add/drop move was found for the remaining week".to_owned(),
            );
        }
    }
    if let Some(plan) = &sleeper_plan {
        warnings.extend(plan.warnings.iter().cloned());
    }
    if let Some(plan) = &goalie_plan {
        warnings.extend(plan.warnings.iter().cloned());
    }
    warnings.push("Briefing is advisory and does not mutate the fantasy platform".to_owned());

    let next_goalie_refresh_utc = goalie_plan
        .as_ref()
        .and_then(|plan| plan.next_required_refresh_utc);
    let next_goalie_safety_check_utc = goalie_plan
        .as_ref()
        .and_then(|plan| plan.next_safety_check_utc);
    let next_goalie_lock_utc = goalie_plan
        .as_ref()
        .and_then(|plan| plan.next_game_lock_utc);
    let goalie_refreshes_due_now = goalie_plan
        .as_ref()
        .map(|plan| plan.refreshes_due_now)
        .unwrap_or_default();
    let goalie_safety_checks_due_now = goalie_plan
        .as_ref()
        .map(|plan| plan.safety_checks_due_now)
        .unwrap_or_default();

    FantasyMorningBriefingView {
        schema: FANTASY_MORNING_BRIEFING_SCHEMA.to_owned(),
        date: injury_plan.date,
        generated_at,
        evaluated_at,
        timezone,
        injury_plan,
        goalie_plan,
        budget,
        pickup_plan,
        sleeper_plan,
        next_goalie_refresh_utc,
        next_goalie_safety_check_utc,
        next_goalie_lock_utc,
        goalie_refreshes_due_now,
        goalie_safety_checks_due_now,
        actions,
        material_fingerprint,
        suppressed_unchanged: false,
        warnings,
    }
}

fn append_goalie_stream_pairing(
    message: &mut String,
    player_key: &str,
    pickup_plan: Option<&FantasyWeeklyPickupView>,
) {
    if let Some(row) = pickup_plan.and_then(|plan| {
        plan.rows
            .iter()
            .find(|row| row.add_player_key == player_key)
    }) {
        message.push_str(&format!(
            "; weekly optimizer pairs the add with dropping {} ({:+.2} projected value)",
            row.drop_player, row.projected_value_delta
        ));
    } else {
        message.push_str(
            "; no legal drop pairing is available—verify an open roster spot before executing",
        );
    }
}

pub fn resolve_fantasy_player_status(
    player_key: impl Into<String>,
    observations: &[FantasyStatusObservation],
    now: DateTime<Utc>,
    max_age_minutes: i64,
) -> FantasyResolvedPlayerStatus {
    let player_key = player_key.into();
    let latest = observations
        .iter()
        .filter(|observation| observation.player_key == player_key)
        .max_by(|a, b| {
            a.observed_at
                .cmp(&b.observed_at)
                .then_with(|| a.fetched_at.cmp(&b.fetched_at))
                .then_with(|| a.source.cmp(&b.source))
        });
    let Some(observation) = latest else {
        return FantasyResolvedPlayerStatus {
            player_key,
            reported_status: FantasyPlayerAvailabilityStatus::Unknown,
            effective_status: FantasyPlayerAvailabilityStatus::Unknown,
            freshness: FantasyObservationFreshness::Missing,
            confidence: FantasyObservationConfidence::Unknown,
            source: None,
            source_url: None,
            observed_at: None,
            age_minutes: None,
            requires_pregame_refresh: true,
            detail: None,
        };
    };
    let age_minutes = now
        .signed_duration_since(observation.observed_at)
        .num_minutes();
    let freshness = if age_minutes < -5 {
        FantasyObservationFreshness::FutureDated
    } else if age_minutes > max_age_minutes.max(0) {
        FantasyObservationFreshness::Stale
    } else {
        FantasyObservationFreshness::Fresh
    };
    let effective_status = if freshness == FantasyObservationFreshness::Fresh {
        observation.status
    } else {
        FantasyPlayerAvailabilityStatus::Unknown
    };
    let requires_pregame_refresh = freshness != FantasyObservationFreshness::Fresh
        || matches!(
            observation.status,
            FantasyPlayerAvailabilityStatus::DayToDay
                | FantasyPlayerAvailabilityStatus::GameTimeDecision
                | FantasyPlayerAvailabilityStatus::Unknown
        )
        || observation.confidence != FantasyObservationConfidence::Confirmed;
    FantasyResolvedPlayerStatus {
        player_key,
        reported_status: observation.status,
        effective_status,
        freshness,
        confidence: observation.confidence,
        source: Some(observation.source.clone()),
        source_url: observation.source_url.clone(),
        observed_at: Some(observation.observed_at),
        age_minutes: Some(age_minutes),
        requires_pregame_refresh,
        detail: observation.detail.clone(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyLineupPlayerInput {
    pub player_key: String,
    pub display_name: String,
    pub nhl_team: String,
    pub platform_positions: Vec<Position>,
    pub projected_value: f64,
    pub has_game: bool,
    pub status: FantasyPlayerAvailabilityStatus,
    /// Exact active slot id such as `LW1` when that player's game has locked.
    /// `None` with `locked=true` means the player is locked outside an active slot.
    pub locked_slot: Option<String>,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FantasyActiveSlot {
    pub slot_id: String,
    pub kind: FantasyActiveSlotKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyLineupAssignmentRow {
    pub slot_id: String,
    pub slot_kind: FantasyActiveSlotKind,
    pub player_key: String,
    pub player: String,
    pub nhl_team: String,
    pub platform_positions: Vec<Position>,
    pub projected_value: f64,
    pub has_game: bool,
    pub status: FantasyPlayerAvailabilityStatus,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyReserveAssignmentRow {
    pub reserve_slot: String,
    pub player_key: String,
    pub player: String,
    pub status: FantasyPlayerAvailabilityStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyBenchAssignmentRow {
    pub bench_slot: String,
    pub player_key: String,
    pub player: String,
    pub nhl_team: String,
    pub platform_positions: Vec<Position>,
    pub projected_value: f64,
    pub has_game: bool,
    pub status: FantasyPlayerAvailabilityStatus,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FantasyDailyLineupView {
    pub schema: String,
    pub rules: FantasyAssistantRules,
    pub active: Vec<FantasyLineupAssignmentRow>,
    pub bench: Vec<String>,
    #[serde(default)]
    pub bench_assignments: Vec<FantasyBenchAssignmentRow>,
    pub injured_reserve: Vec<FantasyReserveAssignmentRow>,
    pub injured_reserve_plus: Vec<FantasyReserveAssignmentRow>,
    pub overflow: Vec<String>,
    pub missing_active_slots: Vec<FantasyActiveSlot>,
    pub projected_active_value: f64,
    pub usable_starts: usize,
    pub warnings: Vec<String>,
}

const MAX_ACTIVE_ASSIGNMENTS: usize = 32;

#[derive(Debug, Clone, Copy)]
struct AssignmentState {
    score: f64,
    assignment_count: usize,
    assignments: [u32; MAX_ACTIVE_ASSIGNMENTS],
}

impl AssignmentState {
    fn empty() -> Self {
        Self {
            score: 0.0,
            assignment_count: 0,
            assignments: [0; MAX_ACTIVE_ASSIGNMENTS],
        }
    }

    fn push(&mut self, player_index: usize, slot_index: usize) {
        self.assignments[self.assignment_count] = ((player_index as u32) << 16) | slot_index as u32;
        self.assignment_count += 1;
    }

    fn assignment_codes(&self) -> &[u32] {
        &self.assignments[..self.assignment_count]
    }

    fn into_assignments(self) -> Vec<(usize, usize)> {
        self.assignment_codes()
            .iter()
            .map(|code| ((code >> 16) as usize, (code & 0xffff) as usize))
            .collect()
    }
}

pub fn build_fantasy_daily_lineup(
    rules: FantasyAssistantRules,
    mut players: Vec<FantasyLineupPlayerInput>,
) -> Result<FantasyDailyLineupView, String> {
    rules.validate()?;
    players.sort_by(|a, b| a.player_key.cmp(&b.player_key));
    let mut warnings = Vec::new();

    let mut ir = Vec::new();
    let mut ir_plus = Vec::new();
    let mut reserved_keys = BTreeSet::new();
    for player in players
        .iter()
        .filter(|player| player.status.strict_ir_eligible())
    {
        if ir.len() < rules.ir_slots as usize {
            ir.push(reserve_row("IR", ir.len() + 1, player));
            reserved_keys.insert(player.player_key.clone());
        }
    }
    for player in &players {
        if reserved_keys.contains(&player.player_key) || !player.status.ir_plus_eligible() {
            continue;
        }
        if ir_plus.len() < rules.ir_plus_slots as usize {
            ir_plus.push(reserve_row("IR+", ir_plus.len() + 1, player));
            reserved_keys.insert(player.player_key.clone());
        }
    }

    let mut standard = players
        .into_iter()
        .filter(|player| !reserved_keys.contains(&player.player_key))
        .collect::<Vec<_>>();
    standard.sort_by(|a, b| {
        b.projected_value
            .total_cmp(&a.projected_value)
            .then_with(|| a.player_key.cmp(&b.player_key))
    });
    let overflow = if standard.len() > rules.standard_roster_capacity() {
        standard
            .drain(rules.standard_roster_capacity()..)
            .map(|player| player.display_name)
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    if !overflow.is_empty() {
        warnings.push(format!(
            "{} player(s) exceed the {}-player standard roster capacity",
            overflow.len(),
            rules.standard_roster_capacity()
        ));
    }

    let slots = rules.expanded_active_slots();
    let slot_by_id = slots
        .iter()
        .enumerate()
        .map(|(index, slot)| (slot.slot_id.clone(), index))
        .collect::<BTreeMap<_, _>>();
    let mut occupied_slots = BTreeSet::new();
    let mut assigned_players = BTreeSet::new();
    let mut active = Vec::new();

    for player in standard.iter().filter(|player| player.locked) {
        let Some(slot_id) = player.locked_slot.as_ref() else {
            assigned_players.insert(player.player_key.clone());
            continue;
        };
        let Some(slot_index) = slot_by_id.get(slot_id).copied() else {
            warnings.push(format!(
                "{} is locked to unknown slot {}",
                player.display_name, slot_id
            ));
            assigned_players.insert(player.player_key.clone());
            continue;
        };
        let slot = &slots[slot_index];
        if occupied_slots.contains(&slot_index) || !slot.kind.accepts(&player.platform_positions) {
            warnings.push(format!(
                "{} has an invalid locked assignment to {}",
                player.display_name, slot_id
            ));
            assigned_players.insert(player.player_key.clone());
            continue;
        }
        occupied_slots.insert(slot_index);
        assigned_players.insert(player.player_key.clone());
        active.push(active_row(slot, player));
    }

    let available_slots = slots
        .iter()
        .enumerate()
        .filter(|(index, _)| !occupied_slots.contains(index))
        .map(|(_, slot)| slot.clone())
        .collect::<Vec<_>>();
    let candidates = standard
        .iter()
        .filter(|player| !assigned_players.contains(&player.player_key) && !player.locked)
        .collect::<Vec<_>>();
    let matched = maximum_weight_assignment(&candidates, &available_slots);
    for (player_index, slot_index) in matched {
        let player = candidates[player_index];
        let slot = &available_slots[slot_index];
        assigned_players.insert(player.player_key.clone());
        active.push(active_row(slot, player));
    }

    active.sort_by(|a, b| {
        let a_index = slot_by_id.get(&a.slot_id).copied().unwrap_or(usize::MAX);
        let b_index = slot_by_id.get(&b.slot_id).copied().unwrap_or(usize::MAX);
        a_index.cmp(&b_index)
    });
    let bench_players = standard
        .iter()
        .filter(|player| !active.iter().any(|row| row.player_key == player.player_key))
        .collect::<Vec<_>>();
    let bench = bench_players
        .iter()
        .map(|player| player.display_name.clone())
        .collect::<Vec<_>>();
    let bench_assignments = bench_players
        .iter()
        .enumerate()
        .map(|(index, player)| FantasyBenchAssignmentRow {
            bench_slot: format!("BN{}", index + 1),
            player_key: player.player_key.clone(),
            player: player.display_name.clone(),
            nhl_team: player.nhl_team.clone(),
            platform_positions: player.platform_positions.clone(),
            projected_value: player.projected_value,
            has_game: player.has_game,
            status: player.status,
            locked: player.locked,
        })
        .collect::<Vec<_>>();
    if bench.len() > rules.bench_slots as usize {
        warnings.push(format!(
            "{} players are outside active slots; only {} bench slots are configured",
            bench.len(),
            rules.bench_slots
        ));
    }

    let active_slot_ids = active
        .iter()
        .map(|row| row.slot_id.as_str())
        .collect::<BTreeSet<_>>();
    let missing_active_slots = slots
        .into_iter()
        .filter(|slot| !active_slot_ids.contains(slot.slot_id.as_str()))
        .collect::<Vec<_>>();
    let projected_active_value = active
        .iter()
        .filter(|row| row.has_game && row.status.expected_available())
        .map(|row| row.projected_value)
        .sum();
    let usable_starts = active
        .iter()
        .filter(|row| {
            row.has_game && row.status.expected_available() && row.projected_value.is_finite()
        })
        .count();

    for player in standard
        .iter()
        .filter(|player| player.has_game && !player.status.expected_available())
    {
        warnings.push(format!(
            "{} has a game but status {:?} is not treated as available",
            player.display_name, player.status
        ));
    }

    Ok(FantasyDailyLineupView {
        schema: FANTASY_DAILY_LINEUP_SCHEMA.to_owned(),
        rules,
        active,
        bench,
        bench_assignments,
        injured_reserve: ir,
        injured_reserve_plus: ir_plus,
        overflow,
        missing_active_slots,
        projected_active_value,
        usable_starts,
        warnings,
    })
}

fn reserve_row(
    prefix: &str,
    number: usize,
    player: &FantasyLineupPlayerInput,
) -> FantasyReserveAssignmentRow {
    FantasyReserveAssignmentRow {
        reserve_slot: format!("{prefix}{number}"),
        player_key: player.player_key.clone(),
        player: player.display_name.clone(),
        status: player.status,
    }
}

fn active_row(
    slot: &FantasyActiveSlot,
    player: &FantasyLineupPlayerInput,
) -> FantasyLineupAssignmentRow {
    FantasyLineupAssignmentRow {
        slot_id: slot.slot_id.clone(),
        slot_kind: slot.kind,
        player_key: player.player_key.clone(),
        player: player.display_name.clone(),
        nhl_team: player.nhl_team.clone(),
        platform_positions: player.platform_positions.clone(),
        projected_value: player.projected_value,
        has_game: player.has_game,
        status: player.status,
        locked: player.locked,
    }
}

fn maximum_weight_assignment(
    players: &[&FantasyLineupPlayerInput],
    slots: &[FantasyActiveSlot],
) -> Vec<(usize, usize)> {
    if slots.is_empty() || players.is_empty() {
        return Vec::new();
    }
    debug_assert!(slots.len() < usize::BITS as usize);
    debug_assert!(slots.len() <= MAX_ACTIVE_ASSIGNMENTS);
    debug_assert!(players.len() <= u16::MAX as usize);
    let state_count = 1usize << slots.len();
    let mut states = vec![None::<AssignmentState>; state_count];
    states[0] = Some(AssignmentState::empty());
    for (player_index, player) in players.iter().enumerate() {
        // Adding a slot always increases the mask. Walking masks backwards means
        // a state created for this player cannot be visited again until the next
        // player, avoiding a full clone of the assignment table per player.
        for mask in (0..state_count).rev() {
            let Some(state) = states[mask] else {
                continue;
            };
            for (slot_index, slot) in slots.iter().enumerate() {
                let bit = 1usize << slot_index;
                if mask & bit != 0 || !slot.kind.accepts(&player.platform_positions) {
                    continue;
                }
                let mut next = state;
                next.score += if player.has_game && player.status.expected_available() {
                    player.projected_value
                } else {
                    0.0
                };
                next.push(player_index, slot_index);
                let next_mask = mask | bit;
                let should_replace = states[next_mask].as_ref().is_none_or(|current| {
                    next.score > current.score
                        || (next.score == current.score
                            && next.assignment_codes() < current.assignment_codes())
                });
                if should_replace {
                    states[next_mask] = Some(next);
                }
            }
        }
    }
    states
        .into_iter()
        .enumerate()
        .filter_map(|(mask, state)| state.map(|state| (mask, state)))
        .max_by(|(a_mask, a), (b_mask, b)| {
            a_mask
                .count_ones()
                .cmp(&b_mask.count_ones())
                .then_with(|| a.score.total_cmp(&b.score))
                .then_with(|| b.assignment_codes().cmp(a.assignment_codes()))
        })
        .map_or_else(Vec::new, |(_, state)| state.into_assignments())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn identities() -> Vec<FantasyDraftIdentityInput> {
        vec![
            FantasyDraftIdentityInput {
                player_key: "mcdavid".to_owned(),
                display_name: "Connor McDavid".to_owned(),
                aliases: vec!["C. McDavid".to_owned()],
            },
            FantasyDraftIdentityInput {
                player_key: "darren-raddysh".to_owned(),
                display_name: "Darren Raddysh".to_owned(),
                aliases: Vec::new(),
            },
        ]
    }

    fn empty_taken() -> FantasyTakenImportView {
        import_fantasy_taken_players("", &[]).unwrap()
    }

    fn draft_candidate(
        key: &str,
        positions: Vec<Position>,
        quality: f64,
    ) -> FantasyDraftCandidateInput {
        FantasyDraftCandidateInput {
            player_key: key.to_owned(),
            player: key.to_owned(),
            nhl_team: "NYR".to_owned(),
            platform_positions: positions,
            league_scored_quality: quality,
            replacement_level: 50.0,
            incremental_usable_starts: 1.0,
            quiet_slate_games: 1.0,
            schedule_collision_rate: 0.5,
            playoff_incremental_usable_starts: 0.0,
            playoff_usable_value_delta: 0.0,
            risk_penalty: 0.0,
        }
    }

    fn player(key: &str, positions: Vec<Position>, value: f64) -> FantasyLineupPlayerInput {
        FantasyLineupPlayerInput {
            player_key: key.to_owned(),
            display_name: key.to_owned(),
            nhl_team: "NYR".to_owned(),
            platform_positions: positions,
            projected_value: value,
            has_game: true,
            status: FantasyPlayerAvailabilityStatus::Healthy,
            locked_slot: None,
            locked: false,
        }
    }

    #[test]
    fn configured_rules_match_league_contract() {
        let rules = FantasyAssistantRules::configured_2026();
        assert_eq!(rules.active_slot_count(), 12);
        assert_eq!(rules.standard_roster_capacity(), 16);
        assert_eq!(rules.total_capacity_with_reserve(), 20);
        assert_eq!(rules.weekly_acquisition_limit, 4);
        assert_eq!(rules.waiver_days, 2);
        assert_eq!(rules.playoff_start, None);
        assert_eq!(rules.playoff_rounds, 3);
        assert!(rules.validate().is_ok());
    }

    #[test]
    fn playoff_calendar_requires_monday_and_one_to_four_rounds() {
        let mut rules = FantasyAssistantRules::configured_2026();
        rules.playoff_start = Some(NaiveDate::from_ymd_opt(2027, 3, 16).unwrap());
        assert_eq!(
            rules.validate().unwrap_err(),
            "fantasy playoff start must be a Monday"
        );
        rules.playoff_start = Some(NaiveDate::from_ymd_opt(2027, 3, 15).unwrap());
        rules.playoff_rounds = 5;
        assert_eq!(
            rules.validate().unwrap_err(),
            "fantasy playoff rounds must be between one and four"
        );
    }

    #[test]
    fn rules_reject_lineups_larger_than_assignment_capacity() {
        let mut rules = FantasyAssistantRules::configured_2026();
        rules.active_slots = BTreeMap::from([(
            FantasyActiveSlotKind::Center,
            (MAX_ACTIVE_ASSIGNMENTS + 1) as u8,
        )]);

        assert_eq!(
            rules.validate().unwrap_err(),
            "fantasy assistant rules support at most 32 active slots"
        );
    }

    #[test]
    fn utility_accepts_skater_and_rejects_goalie() {
        assert!(FantasyActiveSlotKind::Utility.accepts(&[Position::Center]));
        assert!(FantasyActiveSlotKind::Utility.accepts(&[Position::Defense]));
        assert!(!FantasyActiveSlotKind::Utility.accepts(&[Position::Goalie]));
    }

    #[test]
    fn multi_position_player_is_assigned_once_and_preserves_wing_gap() {
        let mut rules = FantasyAssistantRules::configured_2026();
        rules.active_slots = BTreeMap::from([
            (FantasyActiveSlotKind::Center, 1),
            (FantasyActiveSlotKind::LeftWing, 1),
        ]);
        rules.bench_slots = 1;
        let view = build_fantasy_daily_lineup(
            rules,
            vec![
                player("flex", vec![Position::Center, Position::LeftWing], 8.0),
                player("center", vec![Position::Center], 7.0),
            ],
        )
        .unwrap();
        assert_eq!(view.active.len(), 2);
        assert_eq!(
            view.active
                .iter()
                .filter(|row| row.player_key == "flex")
                .count(),
            1
        );
        assert_eq!(
            view.active
                .iter()
                .find(|row| row.slot_kind == FantasyActiveSlotKind::LeftWing)
                .unwrap()
                .player_key,
            "flex"
        );
    }

    #[test]
    fn third_goalie_can_use_bench_but_not_utility() {
        let mut rules = FantasyAssistantRules::configured_2026();
        rules.active_slots = BTreeMap::from([
            (FantasyActiveSlotKind::Goalie, 2),
            (FantasyActiveSlotKind::Utility, 1),
        ]);
        rules.bench_slots = 1;
        let view = build_fantasy_daily_lineup(
            rules,
            vec![
                player("g1", vec![Position::Goalie], 8.0),
                player("g2", vec![Position::Goalie], 7.0),
                player("g3", vec![Position::Goalie], 6.0),
                player("d1", vec![Position::Defense], 5.0),
            ],
        )
        .unwrap();
        assert_eq!(
            view.active
                .iter()
                .filter(|row| row.slot_kind == FantasyActiveSlotKind::Goalie)
                .count(),
            2
        );
        assert_eq!(
            view.active
                .iter()
                .find(|row| row.slot_kind == FantasyActiveSlotKind::Utility)
                .unwrap()
                .player_key,
            "d1"
        );
        assert!(view.bench.contains(&"g3".to_owned()));
    }

    #[test]
    fn strict_ir_is_filled_before_ir_plus() {
        let mut ir_player = player("ir", vec![Position::Defense], 4.0);
        ir_player.status = FantasyPlayerAvailabilityStatus::InjuredReserve;
        let mut dtd_player = player("dtd", vec![Position::Center], 5.0);
        dtd_player.status = FantasyPlayerAvailabilityStatus::DayToDay;
        let view = build_fantasy_daily_lineup(
            FantasyAssistantRules::configured_2026(),
            vec![ir_player, dtd_player],
        )
        .unwrap();
        assert_eq!(view.injured_reserve[0].player_key, "ir");
        assert_eq!(view.injured_reserve_plus[0].player_key, "dtd");
    }

    #[test]
    fn locked_active_player_cannot_be_displaced() {
        let mut rules = FantasyAssistantRules::configured_2026();
        rules.active_slots = BTreeMap::from([(FantasyActiveSlotKind::Center, 1)]);
        rules.bench_slots = 1;
        let mut locked = player("locked", vec![Position::Center], 1.0);
        locked.locked = true;
        locked.locked_slot = Some("C1".to_owned());
        let view = build_fantasy_daily_lineup(
            rules,
            vec![locked, player("better", vec![Position::Center], 10.0)],
        )
        .unwrap();
        assert_eq!(view.active[0].player_key, "locked");
        assert!(view.bench.contains(&"better".to_owned()));
    }

    #[test]
    fn unavailable_active_player_does_not_count_as_a_usable_start() {
        let mut rules = FantasyAssistantRules::configured_2026();
        rules.active_slots = BTreeMap::from([(FantasyActiveSlotKind::Center, 1)]);
        rules.bench_slots = 0;
        rules.ir_slots = 0;
        rules.ir_plus_slots = 0;
        let mut unavailable = player("out", vec![Position::Center], 10.0);
        unavailable.status = FantasyPlayerAvailabilityStatus::Out;

        let view = build_fantasy_daily_lineup(rules, vec![unavailable]).unwrap();

        assert_eq!(view.active[0].player_key, "out");
        assert_eq!(view.usable_starts, 0);
        assert_eq!(view.projected_active_value, 0.0);
        assert!(view.warnings.iter().any(|warning| warning.contains("out")));
    }

    #[test]
    fn unknown_status_is_not_treated_as_confirmed_available() {
        let mut rules = FantasyAssistantRules::configured_2026();
        rules.active_slots = BTreeMap::from([(FantasyActiveSlotKind::Center, 1)]);
        rules.bench_slots = 0;
        let mut unknown = player("unknown", vec![Position::Center], 10.0);
        unknown.status = FantasyPlayerAvailabilityStatus::Unknown;
        let view = build_fantasy_daily_lineup(rules, vec![unknown]).unwrap();

        assert_eq!(view.usable_starts, 0);
        assert_eq!(view.projected_active_value, 0.0);
    }

    #[test]
    fn stale_status_resolves_unknown_and_requires_refresh() {
        let now = Utc.with_ymd_and_hms(2026, 10, 5, 14, 0, 0).unwrap();
        let observation = FantasyStatusObservation {
            player_key: "player".to_owned(),
            status: FantasyPlayerAvailabilityStatus::Healthy,
            source: "league-export".to_owned(),
            source_url: None,
            observed_at: now - Duration::hours(7),
            fetched_at: now - Duration::hours(6),
            confidence: FantasyObservationConfidence::Confirmed,
            detail: None,
        };
        let resolved = resolve_fantasy_player_status("player", &[observation], now, 360);

        assert_eq!(resolved.freshness, FantasyObservationFreshness::Stale);
        assert_eq!(
            resolved.effective_status,
            FantasyPlayerAvailabilityStatus::Unknown
        );
        assert!(resolved.requires_pregame_refresh);
    }

    #[test]
    fn fresh_confirmed_healthy_status_is_actionable() {
        let now = Utc.with_ymd_and_hms(2026, 10, 5, 14, 0, 0).unwrap();
        let observation = FantasyStatusObservation {
            player_key: "player".to_owned(),
            status: FantasyPlayerAvailabilityStatus::Healthy,
            source: "league-export".to_owned(),
            source_url: Some("https://example.test/status".to_owned()),
            observed_at: now - Duration::minutes(15),
            fetched_at: now - Duration::minutes(10),
            confidence: FantasyObservationConfidence::Confirmed,
            detail: None,
        };
        let resolved = resolve_fantasy_player_status("player", &[observation], now, 360);

        assert_eq!(resolved.freshness, FantasyObservationFreshness::Fresh);
        assert_eq!(
            resolved.effective_status,
            FantasyPlayerAvailabilityStatus::Healthy
        );
        assert!(!resolved.requires_pregame_refresh);
    }

    #[test]
    fn taken_newline_import_matches_aliases_and_preserves_unresolved_rows() {
        let view = import_fantasy_taken_players(
            "Connor McDavid\nC. McDavid\nMystery Player\nDarren Raddysh\n",
            &identities(),
        )
        .unwrap();

        assert_eq!(view.matched_player_keys, vec!["darren-raddysh", "mcdavid"]);
        assert_eq!(view.matched, 2);
        assert_eq!(view.duplicates, 1);
        assert_eq!(view.unresolved, 1);
        assert_eq!(view.rows.len(), 4);
    }

    #[test]
    fn taken_csv_import_accepts_common_quoted_player_column() {
        let input = "Rank,Player Name,Team\n1,\"McDavid, Connor\",EDM\n2,Darren Raddysh,TBL\n";
        let pool = vec![
            FantasyDraftIdentityInput {
                player_key: "mcdavid".to_owned(),
                display_name: "Connor McDavid".to_owned(),
                aliases: vec!["McDavid, Connor".to_owned()],
            },
            identities().into_iter().nth(1).unwrap(),
        ];
        let view = import_fantasy_taken_players(input, &pool).unwrap();

        assert_eq!(view.matched, 2);
        assert_eq!(view.rows[0].row_number, 2);
        assert_eq!(view.rows[0].matched_player_key.as_deref(), Some("mcdavid"));
    }

    #[test]
    fn taken_import_never_collapses_ambiguous_canonical_names() {
        let pool = vec![
            FantasyDraftIdentityInput {
                player_key: "one".to_owned(),
                display_name: "Alex Smith".to_owned(),
                aliases: Vec::new(),
            },
            FantasyDraftIdentityInput {
                player_key: "two".to_owned(),
                display_name: "Alex Smith".to_owned(),
                aliases: Vec::new(),
            },
        ];
        let view = import_fantasy_taken_players("Alex Smith", &pool).unwrap();

        assert_eq!(view.ambiguous, 1);
        assert!(view.matched_player_keys.is_empty());
        assert_eq!(view.rows[0].candidates.len(), 2);
    }

    #[test]
    fn eligibility_csv_preserves_common_multi_position_combinations() {
        let input = "Player Name,Eligible Positions\nConnor McDavid,C/LW\nDarren Raddysh,\"D\"\n";
        let view = import_fantasy_platform_eligibility(input, &identities()).unwrap();

        assert_eq!(view.imported, 2);
        assert_eq!(
            view.rows[0].positions,
            vec![Position::Center, Position::LeftWing]
        );
        assert_eq!(view.rows[1].positions, vec![Position::Defense]);
    }

    #[test]
    fn eligibility_csv_ignores_yahoo_util_roster_slot() {
        let input = "Player Name,Eligible Positions\nConnor McDavid,\"C,Util\"\nDarren Raddysh,\"D,Util\"\n";
        let view = import_fantasy_platform_eligibility(input, &identities()).unwrap();

        assert_eq!(view.imported, 2);
        assert_eq!(view.invalid, 0);
        assert_eq!(view.rows[0].positions, vec![Position::Center]);
        assert_eq!(view.rows[1].positions, vec![Position::Defense]);
    }

    #[test]
    fn eligibility_csv_accepts_yahoo_split_name_columns() {
        let input = "ID,Last Name,First Name,Eligible Positions\n1,McDavid,Connor,\"C,Util\"\n";
        let view = import_fantasy_platform_eligibility(input, &identities()).unwrap();

        assert_eq!(view.imported, 1);
        assert_eq!(view.invalid, 0);
        assert_eq!(view.rows[0].supplied_name, "Connor McDavid");
        assert_eq!(view.rows[0].positions, vec![Position::Center]);
    }

    #[test]
    fn eligibility_csv_retains_unresolved_and_invalid_rows() {
        let input = "Name,Position\nMystery Player,LW/RW\nConnor McDavid,W\n";
        let view = import_fantasy_platform_eligibility(input, &identities()).unwrap();

        assert_eq!(view.unresolved, 1);
        assert_eq!(view.invalid, 1);
        assert!(view.rows.iter().all(|row| row.matched_player_key.is_none()));
    }

    #[test]
    fn weekly_budget_uses_pacific_monday_sunday_and_hard_fence() {
        let now = Utc.with_ymd_and_hms(2026, 11, 5, 18, 0, 0).unwrap();
        let acquisitions = [1, 2, 3, 4]
            .into_iter()
            .map(|day| FantasyAcquisitionInput {
                effective_at: Utc.with_ymd_and_hms(2026, 11, day, 18, 0, 0).unwrap(),
                kind: FantasyAcquisitionKind::FreeAgentAdd,
                counts_toward_limit: true,
            })
            .collect::<Vec<_>>();
        let view = build_fantasy_week_budget(now, "America/Los_Angeles", 4, &acquisitions).unwrap();

        assert_eq!(
            view.week_start,
            NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()
        );
        assert_eq!(view.week_end, NaiveDate::from_ymd_opt(2026, 11, 8).unwrap());
        assert_eq!(view.acquisitions_used, 3);
        assert_eq!(view.acquisitions_remaining, 1);
        assert!(view.can_add);

        let mut exhausted = acquisitions;
        exhausted.push(FantasyAcquisitionInput {
            effective_at: Utc.with_ymd_and_hms(2026, 11, 5, 20, 0, 0).unwrap(),
            kind: FantasyAcquisitionKind::WaiverClaim,
            counts_toward_limit: true,
        });
        let view = build_fantasy_week_budget(now, "America/Los_Angeles", 4, &exhausted).unwrap();
        assert_eq!(view.acquisitions_used, 4);
        assert!(!view.can_add);
    }

    #[test]
    fn pacific_week_boundary_respects_utc_date_and_dst() {
        let sunday_late_pacific = Utc.with_ymd_and_hms(2026, 3, 9, 6, 30, 0).unwrap();
        let monday_pacific = Utc.with_ymd_and_hms(2026, 3, 9, 8, 30, 0).unwrap();

        let sunday =
            build_fantasy_week_budget(sunday_late_pacific, "America/Los_Angeles", 4, &[]).unwrap();
        let monday =
            build_fantasy_week_budget(monday_pacific, "America/Los_Angeles", 4, &[]).unwrap();

        assert_eq!(
            sunday.week_start,
            NaiveDate::from_ymd_opt(2026, 3, 2).unwrap()
        );
        assert_eq!(
            monday.week_start,
            NaiveDate::from_ymd_opt(2026, 3, 9).unwrap()
        );
    }

    #[test]
    fn dropped_player_is_unavailable_for_exact_two_day_window() {
        let dropped_at = Utc.with_ymd_and_hms(2026, 10, 5, 16, 0, 0).unwrap();
        let waiver = fantasy_waiver_window("player", dropped_at, 2);
        assert_eq!(
            waiver.clears_at,
            Utc.with_ymd_and_hms(2026, 10, 7, 16, 0, 0).unwrap()
        );
        let before = fantasy_acquisition_availability(
            "player",
            waiver.clears_at - Duration::seconds(1),
            Some(&waiver),
        );
        let at_clear = fantasy_acquisition_availability("player", waiver.clears_at, Some(&waiver));
        assert_eq!(before.status, FantasyMarketStatus::Waivers);
        assert!(!before.usable_now);
        assert_eq!(at_clear.status, FantasyMarketStatus::FreeAgent);
        assert!(at_clear.usable_now);
    }

    fn weekly_move(add: &str, drop: &str, points: f64, available: bool) -> FantasyWeeklyMoveInput {
        let now = Utc.with_ymd_and_hms(2026, 10, 5, 16, 0, 0).unwrap();
        FantasyWeeklyMoveInput {
            add_player_key: add.to_owned(),
            add_player: add.to_owned(),
            drop_player_key: drop.to_owned(),
            drop_player: drop.to_owned(),
            availability: FantasyAcquisitionAvailability {
                player_key: add.to_owned(),
                status: if available {
                    FantasyMarketStatus::FreeAgent
                } else {
                    FantasyMarketStatus::Waivers
                },
                usable_at: if available {
                    now
                } else {
                    now + Duration::days(2)
                },
                usable_now: available,
            },
            incremental_usable_starts: 2.0,
            projected_points_from_incremental_starts: points,
            category_gap_delta: 0.0,
            future_schedule_option_value: 0.0,
            dropped_player_rest_of_week_value: 1.0,
            waiver_reacquisition_cost: 0.5,
            pickup_budget_cost: 0.25,
            uncertainty_discount: 0.25,
        }
    }

    #[test]
    fn friday_injury_reserve_blocks_proactive_move_but_allows_explicit_override() {
        let thursday = Utc.with_ymd_and_hms(2026, 11, 5, 18, 0, 0).unwrap();
        let acquisitions = [2, 3, 4]
            .into_iter()
            .map(|day| FantasyAcquisitionInput {
                effective_at: Utc.with_ymd_and_hms(2026, 11, day, 18, 0, 0).unwrap(),
                kind: FantasyAcquisitionKind::FreeAgentAdd,
                counts_toward_limit: true,
            })
            .collect::<Vec<_>>();
        let budget =
            build_fantasy_week_budget(thursday, "America/Los_Angeles", 4, &acquisitions).unwrap();
        let budget = apply_fantasy_pickup_reserve(
            budget,
            NaiveDate::from_ymd_opt(2026, 11, 5).unwrap(),
            1,
            5,
        )
        .unwrap();
        assert!(budget.can_add);
        assert!(!budget.can_proactively_add);
        assert_eq!(budget.proactive_acquisitions_remaining, 0);
        assert_eq!(budget.injury_reserve_active, 1);

        let protected = build_fantasy_weekly_pickups(
            budget.clone(),
            vec![weekly_move("add", "drop", 7.0, true)],
            5,
        )
        .unwrap();
        assert!(protected.rows.is_empty());
        assert!(protected.warnings[0].contains("reserved for an injury"));

        let injury_override = build_fantasy_weekly_pickups_with_reserve_override(
            budget,
            vec![weekly_move("add", "drop", 7.0, true)],
            5,
            true,
            false,
        )
        .unwrap();
        assert_eq!(injury_override.rows.len(), 1);
    }

    #[test]
    fn exceptional_healthy_move_can_override_reserve_but_uncertainty_blocks_it() {
        let thursday = Utc.with_ymd_and_hms(2026, 11, 5, 18, 0, 0).unwrap();
        let acquisitions = [2, 3, 4]
            .into_iter()
            .map(|day| FantasyAcquisitionInput {
                effective_at: Utc.with_ymd_and_hms(2026, 11, day, 18, 0, 0).unwrap(),
                kind: FantasyAcquisitionKind::FreeAgentAdd,
                counts_toward_limit: true,
            })
            .collect::<Vec<_>>();
        let budget = apply_fantasy_pickup_reserve(
            build_fantasy_week_budget(thursday, "America/Los_Angeles", 4, &acquisitions).unwrap(),
            NaiveDate::from_ymd_opt(2026, 11, 5).unwrap(),
            1,
            5,
        )
        .unwrap();
        let mut candidate = weekly_move("exceptional", "drop", 8.0, true);
        candidate.incremental_usable_starts = 3.0;

        let healthy = build_fantasy_weekly_pickups_with_reserve_override(
            budget.clone(),
            vec![candidate.clone()],
            5,
            false,
            true,
        )
        .unwrap();
        assert_eq!(healthy.rows.len(), 1);
        assert!(healthy.warnings[0].contains("exceptional healthy-roster value"));

        let uncertain = build_fantasy_weekly_pickups_with_reserve_override(
            budget,
            vec![candidate],
            5,
            false,
            false,
        )
        .unwrap();
        assert!(uncertain.rows.is_empty());
        assert!(uncertain.warnings[0].contains("reserved for an injury"));
    }

    #[test]
    fn saturday_releases_unused_injury_reserve() {
        let saturday = Utc.with_ymd_and_hms(2026, 11, 7, 18, 0, 0).unwrap();
        let budget = build_fantasy_week_budget(saturday, "America/Los_Angeles", 4, &[]).unwrap();
        let budget = apply_fantasy_pickup_reserve(
            budget,
            NaiveDate::from_ymd_opt(2026, 11, 7).unwrap(),
            1,
            5,
        )
        .unwrap();
        assert_eq!(budget.injury_reserve_active, 0);
        assert_eq!(budget.proactive_acquisitions_remaining, 4);
        assert!(budget.can_proactively_add);
    }

    #[test]
    fn legacy_saved_rules_receive_pickup_reserve_defaults() {
        let mut value = serde_json::to_value(FantasyAssistantRules::configured_2026()).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("injury_pickup_reserve");
        object.remove("injury_reserve_release_weekday");
        object.remove("playoff_start");
        object.remove("playoff_rounds");

        let rules: FantasyAssistantRules = serde_json::from_value(value).unwrap();
        assert_eq!(rules.injury_pickup_reserve, 1);
        assert_eq!(rules.injury_reserve_release_weekday, 5);
        assert_eq!(rules.playoff_start, None);
        assert_eq!(rules.playoff_rounds, 3);
        rules.validate().unwrap();
    }

    #[test]
    fn weekly_pickups_rank_incremental_value_and_filter_waivers() {
        let budget = build_fantasy_week_budget(
            Utc.with_ymd_and_hms(2026, 10, 5, 16, 0, 0).unwrap(),
            "America/Los_Angeles",
            4,
            &[],
        )
        .unwrap();
        let mut best = weekly_move("best", "bench", 8.0, true);
        best.future_schedule_option_value = 2.0;
        let view = build_fantasy_weekly_pickups(
            budget,
            vec![
                best,
                weekly_move("less", "bench", 5.0, true),
                weekly_move("waiver", "bench", 20.0, false),
            ],
            10,
        )
        .unwrap();

        assert_eq!(view.rows[0].add_player_key, "best");
        assert_eq!(view.rows.len(), 2);
        assert_eq!(view.blocked_waiver_candidates, 1);
        assert!(view.rows[0]
            .reasons
            .iter()
            .any(|reason| reason.contains("saved-playoff-calendar")));
    }

    #[test]
    fn weekly_pickups_refuse_all_moves_when_budget_is_exhausted() {
        let now = Utc.with_ymd_and_hms(2026, 10, 8, 16, 0, 0).unwrap();
        let acquisitions = (0..4)
            .map(|_| FantasyAcquisitionInput {
                effective_at: now,
                kind: FantasyAcquisitionKind::FreeAgentAdd,
                counts_toward_limit: true,
            })
            .collect::<Vec<_>>();
        let budget =
            build_fantasy_week_budget(now, "America/Los_Angeles", 4, &acquisitions).unwrap();
        let view =
            build_fantasy_weekly_pickups(budget, vec![weekly_move("best", "bench", 8.0, true)], 10)
                .unwrap();

        assert!(view.rows.is_empty());
        assert!(!view.budget.can_add);
        assert!(view.warnings[0].contains("limit reached"));
    }

    #[test]
    fn draft_board_excludes_only_resolved_taken_players() {
        let pool = identities();
        let taken = import_fantasy_taken_players("Connor McDavid\nUnknown Person", &pool).unwrap();
        let board = build_fantasy_draft_board(
            "league-test",
            "20252026",
            Vec::new(),
            vec![
                draft_candidate("mcdavid", vec![Position::Center], 200.0),
                draft_candidate("darren-raddysh", vec![Position::Defense], 80.0),
            ],
            taken,
            10,
        )
        .unwrap();

        assert_eq!(board.excluded_taken_players, 1);
        assert_eq!(board.rows.len(), 1);
        assert_eq!(board.rows[0].player_key, "darren-raddysh");
        assert_eq!(board.taken_import.unresolved, 1);
        assert_eq!(board.warnings.len(), 1);
    }

    #[test]
    fn elite_quality_remains_dominant_over_calendar_fit() {
        let mut elite = draft_candidate("elite", vec![Position::Center], 200.0);
        elite.incremental_usable_starts = 0.0;
        elite.quiet_slate_games = 0.0;
        elite.schedule_collision_rate = 1.0;
        let mut calendar = draft_candidate("calendar", vec![Position::LeftWing], 120.0);
        calendar.incremental_usable_starts = 4.0;
        calendar.quiet_slate_games = 10.0;
        calendar.schedule_collision_rate = 0.0;
        calendar.playoff_incremental_usable_starts = 20.0;
        calendar.playoff_usable_value_delta = 100.0;
        let board = build_fantasy_draft_board(
            "league-test",
            "20252026",
            vec![FantasyActiveSlot {
                slot_id: "LW1".to_owned(),
                kind: FantasyActiveSlotKind::LeftWing,
            }],
            vec![calendar, elite],
            empty_taken(),
            10,
        )
        .unwrap();

        assert_eq!(board.rows[0].player_key, "elite");
        assert_eq!(board.rows[1].components.playoff_fit_value, 12.0);
        assert_eq!(
            board.rows[1].best_open_slot,
            Some(FantasyActiveSlotKind::LeftWing)
        );
    }

    #[test]
    fn draft_board_rewards_open_slot_and_multi_position_option_value() {
        let single = draft_candidate("single", vec![Position::Center], 100.0);
        let flexible = draft_candidate(
            "flexible",
            vec![Position::Center, Position::LeftWing],
            100.0,
        );
        let board = build_fantasy_draft_board(
            "league-test",
            "20252026",
            vec![FantasyActiveSlot {
                slot_id: "LW1".to_owned(),
                kind: FantasyActiveSlotKind::LeftWing,
            }],
            vec![single, flexible],
            empty_taken(),
            10,
        )
        .unwrap();

        assert_eq!(board.rows[0].player_key, "flexible");
        assert!(board.rows[0].fills_open_starter);
        assert_eq!(board.rows[0].components.multi_position_flexibility, 2.0);
    }

    #[test]
    fn snake_pick_numbers_cover_first_and_last_draft_slots() {
        assert_eq!(
            fantasy_snake_pick_numbers(14, 14, 8).unwrap(),
            vec![14, 15, 42, 43, 70, 71, 98, 99]
        );
        assert_eq!(
            fantasy_snake_pick_numbers(14, 1, 4).unwrap(),
            vec![1, 28, 29, 56]
        );
        assert!(fantasy_snake_pick_numbers(14, 15, 4).is_err());
    }

    #[test]
    fn draft_simulation_uses_market_order_for_opponents_and_dynamic_strategy() {
        let slots = vec![FantasyActiveSlot {
            slot_id: "C1".to_owned(),
            kind: FantasyActiveSlotKind::Center,
        }];
        let make =
            |key: &str, team: &str, quality: f64, age: u8, market_rank: usize, quiet_games: f64| {
                let mut input = draft_candidate(key, vec![Position::Center], quality);
                input.nhl_team = team.to_owned();
                input.quiet_slate_games = quiet_games;
                FantasyDraftSimulationCandidateInput {
                    candidate: rank_draft_candidate(input, &slots).unwrap(),
                    age: Some(age),
                    market_rank: Some(market_rank),
                    projected_per_game: quality / 82.0,
                    scheduled_dates: BTreeSet::new(),
                }
            };
        let view = build_fantasy_draft_simulation(FantasyDraftSimulationInput {
            league_size: 2,
            draft_slot: 2,
            rounds: 2,
            current_overall_pick: 1,
            scoring_scheme: "test".to_owned(),
            scoring_season: "20252026".to_owned(),
            rules: FantasyAssistantRules::configured_2026(),
            open_slots: slots.clone(),
            initial_roster: Vec::new(),
            calendar: Vec::new(),
            minimum_goalie_appearances: 0,
            replacement_scenarios: 3,
            initial_team_counts: BTreeMap::from([("OLD".to_owned(), 1)]),
            initial_goalies: 0,
            max_goalies: Some(1),
            market_rank_buffer: 2,
            candidates: vec![
                make("market-one", "OLD", 150.0, 31, 1, 0.0),
                make("veteran", "OLD", 120.0, 34, 2, 0.0),
                make("prospect", "NEW", 115.0, 20, 3, 0.0),
                make("depth", "ALT", 80.0, 25, 4, 10.0),
            ],
            strategies: vec![
                FantasyDraftSimulationStrategy::Balanced,
                FantasyDraftSimulationStrategy::YouthUpside,
                FantasyDraftSimulationStrategy::ScheduleFirst,
            ],
        })
        .unwrap();

        assert_eq!(view.snake_picks, vec![2, 3]);
        assert!(view.paths.iter().all(|path| path
            .picks
            .iter()
            .all(|pick| pick.player_key != "market-one")));
        assert_eq!(view.paths[0].picks[0].player_key, "veteran");
        assert_eq!(view.paths[1].picks[0].player_key, "prospect");
        assert_eq!(view.paths[2].picks[0].player_key, "prospect");
        assert_eq!(
            view.paths[0].picks[0].filled_slot,
            Some(FantasyActiveSlotKind::Center)
        );
    }

    #[test]
    fn schedule_first_uses_exact_lineups_and_replacements_use_undrafted_pool() {
        let monday = NaiveDate::from_ymd_opt(2026, 11, 2).unwrap();
        let tuesday = monday + Duration::days(1);
        let mut rules = FantasyAssistantRules::configured_2026();
        rules.active_slots = BTreeMap::from([(FantasyActiveSlotKind::Center, 1)]);
        rules.bench_slots = 2;
        let initial = FantasyDraftCalendarPlayerInput {
            player_key: "initial".to_owned(),
            player: "Initial Center".to_owned(),
            nhl_team: "INI".to_owned(),
            platform_positions: vec![Position::Center],
            projected_per_game: 5.0,
            scheduled_dates: BTreeSet::from([monday]),
        };
        let make = |key: &str,
                    team: &str,
                    quality: f64,
                    market_rank: usize,
                    dates: BTreeSet<NaiveDate>| {
            let mut input = draft_candidate(key, vec![Position::Center], quality);
            input.nhl_team = team.to_owned();
            FantasyDraftSimulationCandidateInput {
                candidate: rank_draft_candidate(input, &[]).unwrap(),
                age: Some(24),
                market_rank: Some(market_rank),
                projected_per_game: quality / 82.0,
                scheduled_dates: dates,
            }
        };
        let view = build_fantasy_draft_simulation(FantasyDraftSimulationInput {
            league_size: 2,
            draft_slot: 2,
            rounds: 1,
            current_overall_pick: 1,
            scoring_scheme: "test".to_owned(),
            scoring_season: "projection".to_owned(),
            rules,
            open_slots: Vec::new(),
            initial_roster: vec![initial],
            calendar: vec![
                FantasyDraftCalendarDateInput {
                    date: monday,
                    nhl_games: 8,
                    quiet_slate: false,
                },
                FantasyDraftCalendarDateInput {
                    date: tuesday,
                    nhl_games: 4,
                    quiet_slate: true,
                },
            ],
            minimum_goalie_appearances: 0,
            replacement_scenarios: 1,
            initial_team_counts: BTreeMap::from([("INI".to_owned(), 1)]),
            initial_goalies: 0,
            max_goalies: Some(0),
            market_rank_buffer: 2,
            candidates: vec![
                make("opponent", "OPP", 200.0, 1, BTreeSet::from([monday])),
                make("collision", "COL", 101.0, 2, BTreeSet::from([monday])),
                make("clear", "CLR", 100.0, 3, BTreeSet::from([tuesday])),
            ],
            strategies: vec![FantasyDraftSimulationStrategy::ScheduleFirst],
        })
        .unwrap();

        let path = &view.paths[0];
        assert_eq!(path.picks[0].player_key, "clear");
        assert_eq!(path.total_usable_starts, 2);
        assert_eq!(path.total_benched_player_games, 0);
        assert_eq!(path.replacement_scenarios.len(), 1);
        assert_eq!(
            path.replacement_scenarios[0].replacement_player_key,
            "collision"
        );
        assert_ne!(
            path.replacement_scenarios[0].replacement_player_key,
            "opponent"
        );
    }

    #[test]
    fn calendar_flags_goalie_minimum_risk_from_weekly_opportunities() {
        let monday = NaiveDate::from_ymd_opt(2026, 11, 2).unwrap();
        let tuesday = monday + Duration::days(1);
        let mut rules = FantasyAssistantRules::configured_2026();
        rules.active_slots = BTreeMap::from([(FantasyActiveSlotKind::Goalie, 2)]);
        let input = FantasyDraftSimulationInput {
            league_size: 2,
            draft_slot: 1,
            rounds: 1,
            current_overall_pick: 1,
            scoring_scheme: "test".to_owned(),
            scoring_season: "projection".to_owned(),
            rules,
            open_slots: Vec::new(),
            initial_roster: Vec::new(),
            calendar: vec![
                FantasyDraftCalendarDateInput {
                    date: monday,
                    nhl_games: 4,
                    quiet_slate: true,
                },
                FantasyDraftCalendarDateInput {
                    date: tuesday,
                    nhl_games: 8,
                    quiet_slate: false,
                },
            ],
            minimum_goalie_appearances: 2,
            replacement_scenarios: 0,
            initial_team_counts: BTreeMap::new(),
            initial_goalies: 0,
            max_goalies: Some(3),
            market_rank_buffer: 2,
            candidates: Vec::new(),
            strategies: Vec::new(),
        };
        let goalie = |key: &str, date: NaiveDate| FantasyDraftCalendarPlayerInput {
            player_key: key.to_owned(),
            player: key.to_owned(),
            nhl_team: key.to_owned(),
            platform_positions: vec![Position::Goalie],
            projected_per_game: 5.0,
            scheduled_dates: BTreeSet::from([date]),
        };

        let risk = evaluate_calendar_weeks(&input, &[goalie("one", monday)]);
        assert_eq!(risk[0].goalie_start_opportunities, 1);
        assert!(!risk[0].goalie_minimum_met);

        let safe =
            evaluate_calendar_weeks(&input, &[goalie("one", monday), goalie("two", tuesday)]);
        assert_eq!(safe[0].goalie_start_opportunities, 2);
        assert!(safe[0].goalie_minimum_met);
    }

    #[test]
    fn replacement_ties_prefer_the_higher_draft_value() {
        let monday = NaiveDate::from_ymd_opt(2026, 11, 2).unwrap();
        let mut rules = FantasyAssistantRules::configured_2026();
        rules.active_slots = BTreeMap::from([(FantasyActiveSlotKind::Center, 1)]);
        let roster = vec![FantasyDraftCalendarPlayerInput {
            player_key: "injured".to_owned(),
            player: "Injured Center".to_owned(),
            nhl_team: "OLD".to_owned(),
            platform_positions: vec![Position::Center],
            projected_per_game: 5.0,
            scheduled_dates: BTreeSet::from([monday]),
        }];
        let replacement = |key: &str, quality: f64| {
            let mut input = draft_candidate(key, vec![Position::Center], quality);
            input.nhl_team = "NEW".to_owned();
            FantasyDraftSimulationCandidateInput {
                candidate: rank_draft_candidate(input, &[]).unwrap(),
                age: Some(24),
                market_rank: None,
                projected_per_game: 2.0,
                scheduled_dates: BTreeSet::from([monday]),
            }
        };
        let candidates = [replacement("higher", 100.0), replacement("lower", 90.0)];
        let input = FantasyDraftSimulationInput {
            league_size: 2,
            draft_slot: 1,
            rounds: 1,
            current_overall_pick: 1,
            scoring_scheme: "test".to_owned(),
            scoring_season: "projection".to_owned(),
            rules,
            open_slots: Vec::new(),
            initial_roster: roster.clone(),
            calendar: vec![FantasyDraftCalendarDateInput {
                date: monday,
                nhl_games: 8,
                quiet_slate: false,
            }],
            minimum_goalie_appearances: 0,
            replacement_scenarios: 1,
            initial_team_counts: BTreeMap::new(),
            initial_goalies: 0,
            max_goalies: Some(0),
            market_rank_buffer: 2,
            candidates: Vec::new(),
            strategies: Vec::new(),
        };
        let stress_weeks = evaluate_calendar_weeks(&input, &roster);
        let scenarios =
            build_replacement_scenarios(&input, &roster, candidates.iter(), &stress_weeks);

        assert_eq!(scenarios.len(), 1);
        assert_eq!(scenarios[0].replacement_player_key, "higher");
    }

    #[test]
    fn morning_briefing_orders_safe_actions_and_has_stable_material_fingerprint() {
        let now = Utc.with_ymd_and_hms(2026, 10, 8, 14, 0, 0).unwrap();
        let rules = FantasyAssistantRules::configured_2026();
        let mut healthy = player("healthy", vec![Position::Center], 8.0);
        healthy.display_name = "Healthy Starter".to_owned();
        let mut injured = player("injured", vec![Position::Defense], 7.0);
        injured.display_name = "Injured Defender".to_owned();
        injured.status = FantasyPlayerAvailabilityStatus::InjuredReserve;
        let mut unknown = player("unknown", vec![Position::RightWing], 6.0);
        unknown.status = FantasyPlayerAvailabilityStatus::Unknown;
        let lineup = build_fantasy_daily_lineup(rules, vec![healthy, injured, unknown]).unwrap();
        let plan = FantasyInjuryPlanView {
            schema: FANTASY_INJURY_PLAN_SCHEMA.to_owned(),
            date: now.date_naive(),
            lineup,
            statuses: vec![FantasyResolvedPlayerStatus {
                player_key: "unknown".to_owned(),
                reported_status: FantasyPlayerAvailabilityStatus::Unknown,
                effective_status: FantasyPlayerAvailabilityStatus::Unknown,
                freshness: FantasyObservationFreshness::Missing,
                confidence: FantasyObservationConfidence::Unknown,
                source: None,
                source_url: None,
                observed_at: None,
                age_minutes: None,
                requires_pregame_refresh: true,
                detail: None,
            }],
            warnings: Vec::new(),
        };
        let budget = build_fantasy_week_budget(now, "America/Los_Angeles", 4, &[]).unwrap();
        let pickup_plan = FantasyWeeklyPickupView {
            schema: FANTASY_WEEKLY_PICKUP_SCHEMA.to_owned(),
            budget: budget.clone(),
            rows: vec![FantasyWeeklyMoveRow {
                rank: 1,
                add_player_key: "available_defender".to_owned(),
                add_player: "Available Defender".to_owned(),
                drop_player_key: "bench_defender".to_owned(),
                drop_player: "Bench Defender".to_owned(),
                incremental_usable_starts: 2.0,
                projected_value_delta: 3.5,
                reasons: vec!["adds 2.0 usable starts".to_owned()],
            }],
            blocked_waiver_candidates: 0,
            warnings: Vec::new(),
        };
        let sleeper_plan = FantasySleeperBoardView {
            schema: FANTASY_SLEEPER_BOARD_SCHEMA.to_owned(),
            scoring_scheme: "league".to_owned(),
            stats_season: "20252026".to_owned(),
            baseline_season: "20242025".to_owned(),
            rows: vec![FantasySleeperRow {
                rank: 1,
                player_key: "available_defender".to_owned(),
                player: "Available Defender".to_owned(),
                nhl_team: "TBL".to_owned(),
                platform_positions: vec![Position::Defense],
                current_gp: 60,
                current_fantasy_per_game: 3.5,
                prior_fantasy_per_game: 1.5,
                score: 30.0,
                confidence: FantasySleeperConfidence::High,
                components: FantasySleeperComponents {
                    league_scoring_growth: 16.0,
                    category_rate_growth: 5.0,
                    power_play_growth: 4.0,
                    quiet_slate_value: 5.0,
                    position_flexibility: 0.0,
                    newcomer_opportunity: 0.0,
                    sample_risk_discount: 0.0,
                },
                reasons: vec!["league-scored rate growth".to_owned()],
            }],
            warnings: Vec::new(),
        };
        let first = build_fantasy_morning_briefing(
            now,
            now,
            "America/Los_Angeles",
            plan.clone(),
            None,
            budget.clone(),
            Some(pickup_plan.clone()),
            Some(sleeper_plan.clone()),
        );
        let second = build_fantasy_morning_briefing(
            now + Duration::minutes(10),
            now,
            "America/Los_Angeles",
            plan,
            None,
            budget,
            Some(pickup_plan),
            Some(sleeper_plan),
        );

        assert_eq!(first.actions[0].kind, FantasyMorningActionKind::MoveToIr);
        assert_eq!(
            first.actions[1].kind,
            FantasyMorningActionKind::RefreshStatus
        );
        assert!(first.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::Start
                && action.player_key.as_deref() == Some("healthy")
        }));
        assert!(!first.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::Start
                && action.player_key.as_deref() == Some("unknown")
        }));
        let pickup = first
            .actions
            .iter()
            .find(|action| action.kind == FantasyMorningActionKind::PickupReview)
            .expect("positive top pickup becomes a morning action");
        assert_eq!(pickup.player_key.as_deref(), Some("available_defender"));
        assert!(pickup.message.contains("+2.0 usable starts"));
        let sleeper = first
            .actions
            .iter()
            .find(|action| action.kind == FantasyMorningActionKind::SleeperWatch)
            .expect("top sleeper becomes a morning watch action");
        assert!(sleeper.message.contains("supports pickup candidate"));
        assert_eq!(first.material_fingerprint, second.material_fingerprint);
        assert_ne!(first.generated_at, second.generated_at);
    }

    #[test]
    fn morning_briefing_explicitly_protects_last_move_when_reserve_is_active() {
        let now = Utc.with_ymd_and_hms(2026, 11, 5, 18, 0, 0).unwrap();
        let rules = FantasyAssistantRules::configured_2026();
        let lineup = build_fantasy_daily_lineup(rules, Vec::new()).unwrap();
        let injury_plan = FantasyInjuryPlanView {
            schema: FANTASY_INJURY_PLAN_SCHEMA.to_owned(),
            date: NaiveDate::from_ymd_opt(2026, 11, 5).unwrap(),
            lineup,
            statuses: Vec::new(),
            warnings: Vec::new(),
        };
        let acquisitions = [2, 3, 4]
            .into_iter()
            .map(|day| FantasyAcquisitionInput {
                effective_at: Utc.with_ymd_and_hms(2026, 11, day, 18, 0, 0).unwrap(),
                kind: FantasyAcquisitionKind::FreeAgentAdd,
                counts_toward_limit: true,
            })
            .collect::<Vec<_>>();
        let budget =
            build_fantasy_week_budget(now, "America/Los_Angeles", 4, &acquisitions).unwrap();
        let budget = apply_fantasy_pickup_reserve(
            budget,
            NaiveDate::from_ymd_opt(2026, 11, 5).unwrap(),
            1,
            5,
        )
        .unwrap();
        let pickup_plan = FantasyWeeklyPickupView {
            schema: FANTASY_WEEKLY_PICKUP_SCHEMA.to_owned(),
            budget: budget.clone(),
            rows: Vec::new(),
            blocked_waiver_candidates: 0,
            warnings: vec![
                "the remaining acquisition budget is reserved for an injury replacement".to_owned(),
            ],
        };

        let briefing = build_fantasy_morning_briefing(
            now,
            now,
            "America/Los_Angeles",
            injury_plan,
            None,
            budget,
            Some(pickup_plan),
            None,
        );
        let action = briefing
            .actions
            .iter()
            .find(|action| action.kind == FantasyMorningActionKind::PickupReview)
            .unwrap();
        assert!(action.message.contains("Protect the final 1 acquisition"));
        assert!(!action.conditional);
    }

    #[test]
    fn morning_goalie_actions_distinguish_reported_roster_and_confirmed_stream() {
        use crate::{
            fantasy_competition::FantasyCompetitionMode,
            fantasy_goalie_plan::{
                build_fantasy_goalie_plan, FantasyGoalieGameInput, FantasyGoaliePlanInput,
                FantasyGoaliePlanPlayerInput, FantasyGoalieStartObservation,
            },
            fantasy_matchup_strategy::FantasyMatchupStrategy,
        };

        let date = NaiveDate::from_ymd_opt(2026, 11, 5).unwrap();
        let next_date = date.succ_opt().unwrap();
        let now = Utc.with_ymd_and_hms(2026, 11, 5, 15, 0, 0).unwrap();
        let game = FantasyGoalieGameInput {
            date,
            start_time_utc: Some(Utc.with_ymd_and_hms(2026, 11, 6, 2, 0, 0).unwrap()),
            opponent: "BOS".to_owned(),
            home: true,
            team_back_to_back: false,
            opponent_offense_index: 1.0,
        };
        let goalie = |key: &str, rostered: bool| FantasyGoaliePlanPlayerInput {
            player_key: key.to_owned(),
            player: key.to_owned(),
            nhl_team: "NYR".to_owned(),
            rostered,
            acquisition_eligible: !rostered,
            games: vec![game.clone()],
            projected_points_per_start: 5.0,
            historical_start_probability: 0.6,
            expected_save_percentage: Some(0.91),
            expected_goals_against_average: Some(2.7),
        };
        let reported = FantasyGoalieStartObservation {
            player_key: "rostered".to_owned(),
            game_date: date,
            state: FantasyGoalieStartState::ReportedStarting,
            source: "beat reporter".to_owned(),
            source_url: None,
            observed_at: now - Duration::minutes(10),
            fetched_at: now - Duration::minutes(9),
            detail: None,
        };
        let confirmed_stream = FantasyGoalieStartObservation {
            player_key: "stream_two".to_owned(),
            game_date: date,
            state: FantasyGoalieStartState::ConfirmedStarting,
            source: "team reporter".to_owned(),
            source_url: None,
            observed_at: now - Duration::minutes(5),
            fetched_at: now - Duration::minutes(4),
            detail: None,
        };
        let mut higher_volume_unconfirmed_stream = goalie("stream_one", false);
        higher_volume_unconfirmed_stream
            .games
            .push(FantasyGoalieGameInput {
                date: next_date,
                start_time_utc: Some(Utc.with_ymd_and_hms(2026, 11, 7, 2, 0, 0).unwrap()),
                opponent: "NJD".to_owned(),
                home: false,
                team_back_to_back: true,
                opponent_offense_index: 1.0,
            });
        let plan_goalies = vec![
            goalie("rostered", true),
            higher_volume_unconfirmed_stream,
            goalie("stream_two", false),
        ];
        let goalie_plan = build_fantasy_goalie_plan(FantasyGoaliePlanInput {
            league: "League".to_owned(),
            team: "Dawgs".to_owned(),
            week_start: date,
            week_end: next_date,
            focus_date: Some(date),
            strategy: FantasyMatchupStrategy::Balanced,
            competition_mode: FantasyCompetitionMode::Categories,
            goalie_slots: 2,
            minimum_goalie_appearances: 2,
            current_goalie_appearances: 0.0,
            evaluated_at: now,
            max_age_minutes: 360,
            acquisitions_remaining: 1,
            goalies: plan_goalies.clone(),
            observations: vec![reported.clone(), confirmed_stream.clone()],
            warnings: Vec::new(),
        })
        .unwrap();
        let mut morning_rules = FantasyAssistantRules::configured_2026();
        morning_rules.active_slots = BTreeMap::from([(FantasyActiveSlotKind::Goalie, 1)]);
        morning_rules.bench_slots = 0;
        let injury_plan = FantasyInjuryPlanView {
            schema: FANTASY_INJURY_PLAN_SCHEMA.to_owned(),
            date,
            lineup: build_fantasy_daily_lineup(
                morning_rules,
                vec![player("rostered", vec![Position::Goalie], 5.0)],
            )
            .unwrap(),
            statuses: Vec::new(),
            warnings: Vec::new(),
        };
        let budget = build_fantasy_week_budget(now, "America/Los_Angeles", 4, &[]).unwrap();
        let briefing = build_fantasy_morning_briefing(
            now + Duration::days(1),
            now,
            "America/Los_Angeles",
            injury_plan.clone(),
            Some(goalie_plan.clone()),
            budget.clone(),
            None,
            None,
        );

        assert!(briefing.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::RefreshGoalie
                && action.player_key.as_deref() == Some("rostered")
                && action.conditional
        }));
        assert!(!briefing
            .actions
            .iter()
            .any(|action| action.kind == FantasyMorningActionKind::StartGoalie));
        assert!(!briefing.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::Start
                && action.player_key.as_deref() == Some("rostered")
        }));
        assert!(briefing.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::GoalieStreamReview
                && action.player_key.as_deref() == Some("stream_two")
                && action.message.contains("Fresh confirmed goalie stream")
                && action.message.contains("no legal drop pairing")
        }));
        assert!(briefing.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::GoalieFallback
                && action.player_key.as_deref() == Some("stream_one")
                && action.message.contains("no legal drop pairing")
        }));
        assert_eq!(
            briefing.next_goalie_refresh_utc,
            Some(Utc.with_ymd_and_hms(2026, 11, 5, 23, 0, 0).unwrap())
        );
        assert_eq!(
            briefing.next_goalie_lock_utc,
            Some(Utc.with_ymd_and_hms(2026, 11, 6, 2, 0, 0).unwrap())
        );
        assert_eq!(briefing.goalie_refreshes_due_now, 0);
        assert_eq!(
            briefing.next_goalie_safety_check_utc,
            Some(Utc.with_ymd_and_hms(2026, 11, 5, 23, 0, 0).unwrap())
        );
        assert_eq!(briefing.goalie_safety_checks_due_now, 0);

        let acquisition_history = (0..3)
            .map(|_| FantasyAcquisitionInput {
                effective_at: now,
                kind: FantasyAcquisitionKind::FreeAgentAdd,
                counts_toward_limit: true,
            })
            .collect::<Vec<_>>();
        let final_move_budget =
            build_fantasy_week_budget(now, "America/Los_Angeles", 4, &acquisition_history).unwrap();
        let pickup_row = |key: &str, player_name: &str| FantasyWeeklyMoveRow {
            rank: 1,
            add_player_key: key.to_owned(),
            add_player: player_name.to_owned(),
            drop_player_key: "bench".to_owned(),
            drop_player: "Bench Player".to_owned(),
            incremental_usable_starts: 2.0,
            projected_value_delta: 3.5,
            reasons: vec!["adds two usable starts".to_owned()],
        };
        let mut primary_pairing = pickup_row("stream_two", "stream_two");
        primary_pairing.rank = 2;
        primary_pairing.drop_player = "Primary Goalie Cut".to_owned();
        let mut fallback_pairing = pickup_row("stream_one", "stream_one");
        fallback_pairing.rank = 3;
        fallback_pairing.drop_player = "Fallback Goalie Cut".to_owned();
        let conflicting_pickups = FantasyWeeklyPickupView {
            schema: FANTASY_WEEKLY_PICKUP_SCHEMA.to_owned(),
            budget: final_move_budget.clone(),
            rows: vec![
                pickup_row("skater", "Skater Pickup"),
                primary_pairing,
                fallback_pairing,
            ],
            blocked_waiver_candidates: 0,
            warnings: Vec::new(),
        };
        let conflict_briefing = build_fantasy_morning_briefing(
            now,
            now,
            "America/Los_Angeles",
            injury_plan.clone(),
            Some(goalie_plan.clone()),
            final_move_budget.clone(),
            Some(conflicting_pickups),
            None,
        );
        assert!(conflict_briefing.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::GoalieStreamReview
                && action.message.contains("final proactive acquisition")
                && action.message.contains("Primary Goalie Cut")
        }));
        assert!(conflict_briefing.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::GoalieFallback
                && action.message.contains("Fallback Goalie Cut")
        }));
        assert!(conflict_briefing.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::PickupReview
                && action.message.contains("choose only one")
                && action.message.contains("stream_two")
        }));

        let two_move_budget =
            build_fantasy_week_budget(now, "America/Los_Angeles", 4, &acquisition_history[..2])
                .unwrap();
        let multi_move_pickups = FantasyWeeklyPickupView {
            schema: FANTASY_WEEKLY_PICKUP_SCHEMA.to_owned(),
            budget: two_move_budget.clone(),
            rows: vec![pickup_row("skater", "Skater Pickup")],
            blocked_waiver_candidates: 0,
            warnings: Vec::new(),
        };
        let multi_move = build_fantasy_morning_briefing(
            now,
            now,
            "America/Los_Angeles",
            injury_plan.clone(),
            Some(goalie_plan.clone()),
            two_move_budget,
            Some(multi_move_pickups),
            None,
        );
        assert!(multi_move.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::PickupReview
                && action.message.starts_with("After verifying availability")
                && !action.message.contains("choose only one")
        }));

        let duplicate_pickups = FantasyWeeklyPickupView {
            schema: FANTASY_WEEKLY_PICKUP_SCHEMA.to_owned(),
            budget: final_move_budget.clone(),
            rows: vec![pickup_row("stream_two", "stream_two")],
            blocked_waiver_candidates: 0,
            warnings: Vec::new(),
        };
        let deduplicated = build_fantasy_morning_briefing(
            now,
            now,
            "America/Los_Angeles",
            injury_plan.clone(),
            Some(goalie_plan.clone()),
            final_move_budget,
            Some(duplicate_pickups),
            None,
        );
        assert!(!deduplicated.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::PickupReview
                && action.player_key.as_deref() == Some("stream_two")
        }));
        assert!(deduplicated.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::GoalieStreamReview
                && action.player_key.as_deref() == Some("stream_two")
                && action.message.contains("weekly optimizer pairs the add")
        }));

        let late = Utc.with_ymd_and_hms(2026, 11, 6, 1, 40, 0).unwrap();
        let late_confirmation = |player_key: &str| FantasyGoalieStartObservation {
            player_key: player_key.to_owned(),
            game_date: date,
            state: FantasyGoalieStartState::ConfirmedStarting,
            source: "team reporter".to_owned(),
            source_url: None,
            observed_at: late - Duration::minutes(5),
            fetched_at: late - Duration::minutes(4),
            detail: None,
        };
        let late_plan = build_fantasy_goalie_plan(FantasyGoaliePlanInput {
            league: "League".to_owned(),
            team: "Dawgs".to_owned(),
            week_start: date,
            week_end: next_date,
            focus_date: Some(date),
            strategy: FantasyMatchupStrategy::Balanced,
            competition_mode: FantasyCompetitionMode::Categories,
            goalie_slots: 2,
            minimum_goalie_appearances: 2,
            current_goalie_appearances: 0.0,
            evaluated_at: late,
            max_age_minutes: 360,
            acquisitions_remaining: 1,
            goalies: plan_goalies,
            observations: vec![
                late_confirmation("rostered"),
                late_confirmation("stream_two"),
            ],
            warnings: Vec::new(),
        })
        .unwrap();
        let late_briefing = build_fantasy_morning_briefing(
            late,
            late,
            "America/Los_Angeles",
            injury_plan,
            Some(late_plan),
            budget,
            None,
            None,
        );
        assert!(late_briefing.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::RefreshGoalie
                && action.player_key.as_deref() == Some("rostered")
                && action.message.contains("Final safety check now")
        }));
        assert!(late_briefing.actions.iter().any(|action| {
            action.kind == FantasyMorningActionKind::GoalieStreamReview
                && action.player_key.as_deref() == Some("stream_two")
                && action.message.contains("Final verification due now")
        }));
        assert!(late_briefing.goalie_safety_checks_due_now >= 2);
    }

    #[test]
    fn sleeper_board_rewards_rate_growth_and_exposes_sample_risk() {
        let input = |key: &str, gp: u32, current: f64, prior: f64| FantasySleeperInput {
            player_key: key.to_owned(),
            player: key.to_owned(),
            nhl_team: "TBL".to_owned(),
            platform_positions: vec![Position::Defense],
            current_gp: gp,
            current_fantasy_per_game: current,
            prior_gp: 60,
            prior_player_existed: true,
            prior_rate_available: true,
            prior_fantasy_per_game: prior,
            current_shots_per_game: 2.0,
            prior_shots_per_game: 1.0,
            current_hits_per_game: Some(1.5),
            prior_hits_per_game: Some(1.0),
            current_blocks_per_game: Some(1.7),
            prior_blocks_per_game: Some(1.0),
            current_pp_points_per_game: 0.30,
            prior_pp_points_per_game: 0.10,
            quiet_slate_rate: 0.25,
        };
        let board = build_fantasy_sleeper_board(
            "league",
            "20252026",
            "20242025",
            vec![
                input("breakout", 55, 4.0, 2.0),
                input("steady", 70, 2.5, 2.4),
                input("too_small", 9, 8.0, 1.0),
                input("risky", 12, 4.0, 2.0),
            ],
            10,
        );

        assert_eq!(board.rows[0].player_key, "breakout");
        assert!(!board.rows.iter().any(|row| row.player_key == "too_small"));
        let risky = board
            .rows
            .iter()
            .find(|row| row.player_key == "risky")
            .unwrap();
        assert!(risky.components.sample_risk_discount > 0.0);
        assert_eq!(risky.confidence, FantasySleeperConfidence::Low);
    }
}
