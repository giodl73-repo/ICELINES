//! Read-only local storage adapter for the fantasy queries.

use crate::{
    datastore::DataStore,
    fantasy_daily::build_fantasy_daily_delta_view,
    fantasy_db::FantasyDb,
    fantasy_decision_review_service::assemble_fantasy_decision_review,
    fantasy_matchup::build_fantasy_matchup_week_view,
    fantasy_readiness_service::{assemble_fantasy_readiness_using, FantasyReadinessAssemblyRequest},
    fantasy_today_service::{FantasyTodayAssemblyError, FantasyTodayAssemblyRequest},
    schedule_remaining::remaining_games_by_team_from_cache,
};
use chrono::NaiveDate;
use icelines_domain_kit::{
    scheme::Scheme, season::Season, season_stats::SeasonType, teams::Position,
};
use icelines_query_contract::fantasy::{FantasyLeagueSnapshot, FantasyReader, FantasyTodayQuery};
use icelines_query_contract::fantasy_daily::{
    FantasyDailyDeltaInput, FantasyDailyDeltaView, FantasyDailyPlayerInput, FantasyDailyTeamInput,
};
use icelines_query_contract::fantasy_matchup::{
    FantasyMatchupScheduleInput, FantasyMatchupTeamTotalInput, FantasyMatchupWeekInput,
    FantasyMatchupWeekView,
};
use icelines_query_contract::fantasy_readiness::{FantasyReadinessView, FantasyReadinessWorkflow};
use icelines_query_contract::fantasy_today::FantasyTodayV2View;
use icelines_query_contract::{
    fantasy_decision_review::FantasyDecisionReviewView,
    roster_shape::RosterShapeValidationView,
    timeframe::Timeframe,
    view_context::{Completeness, SourceKind, SourceState},
};
use std::collections::{BTreeMap, HashMap};

/// Local fantasy storage with daily assembly supplied by the host.
pub struct SnapshotFantasyReader {
    assemble_today: fn(FantasyTodayAssemblyRequest) -> Result<FantasyTodayV2View, FantasyTodayAssemblyError>,
}

impl SnapshotFantasyReader {
    pub const fn new(
        assemble_today: fn(FantasyTodayAssemblyRequest) -> Result<FantasyTodayV2View, FantasyTodayAssemblyError>,
    ) -> Self {
        Self { assemble_today }
    }
}

#[cfg(any(test, feature = "repository-compat"))]
pub type LocalFantasyReader = SnapshotFantasyReader;

#[cfg(any(test, feature = "repository-compat"))]
#[allow(non_upper_case_globals)]
pub const LocalFantasyReader: LocalFantasyReader = SnapshotFantasyReader::new(
    crate::stats_loader::repository_compat::assemble_fantasy_today,
);

impl FantasyReader for SnapshotFantasyReader {
    type Daily = FantasyDailyDeltaView;
    type Matchup = FantasyMatchupWeekView;
    type RosterShape = RosterShapeValidationView;
    type Today = FantasyTodayV2View;
    type Readiness = FantasyReadinessView;
    type Workflow = FantasyReadinessWorkflow;
    type DecisionReview = FantasyDecisionReviewView;

    fn league_snapshot(&self, league: Option<&str>) -> Result<FantasyLeagueSnapshot, String> {
        open_existing_fantasy_db()
            .and_then(|db| db.league_snapshot(league).map_err(|e| e.to_string()))
    }

    fn remaining_games(&self, season: Season) -> HashMap<String, u32> {
        remaining_games_by_team_from_cache(season).remaining_by_team
    }

    fn daily(
        &self,
        date: NaiveDate,
        season: Season,
        season_type: SeasonType,
        league_name: Option<&str>,
    ) -> Result<Self::Daily, String> {
        let db = open_existing_fantasy_db()?;
        let data_root = data_root().ok_or_else(|| "cannot determine home directory".to_string())?;
        if data_root.join("manifest").is_dir() {
            let store = DataStore::open(&data_root).map_err(|e| e.to_string())?;
            build_fantasy_daily_delta_view(&db, &store, date, season, season_type, league_name)
                .map_err(|e| e.to_string())
        } else {
            build_fantasy_daily_missing_cache_view(&db, date, season, season_type, league_name)
        }
    }

    fn matchup(
        &self,
        date: NaiveDate,
        season: Season,
        season_type: SeasonType,
        league_name: Option<&str>,
    ) -> Result<Self::Matchup, String> {
        let db = open_existing_fantasy_db()?;
        let data_root = data_root().ok_or_else(|| "cannot determine home directory".to_string())?;
        if data_root.join("manifest").is_dir() {
            let store = DataStore::open(&data_root).map_err(|e| e.to_string())?;
            build_fantasy_matchup_week_view(&db, &store, date, season, season_type, league_name)
                .map_err(|e| e.to_string())
        } else {
            build_fantasy_matchup_missing_cache_view(&db, date, season, season_type, league_name)
        }
    }

    fn roster_shape(
        &self,
        league_name: Option<&str>,
        team_name: Option<&str>,
        positions: &BTreeMap<String, Vec<Position>>,
    ) -> Result<Vec<Self::RosterShape>, String> {
        let db = open_existing_fantasy_db()?;
        let league = if let Some(name) = league_name {
            db.list_leagues()
                .map_err(|e| e.to_string())?
                .into_iter()
                .find(|league| league.name == name)
                .ok_or_else(|| format!("fantasy league '{name}' not found"))?
        } else {
            db.get_active_league()
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "no active fantasy league found".to_string())?
        };
        let teams = if let Some(team_name) = team_name {
            vec![db
                .get_team_by_name(&league.id, team_name)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("team '{team_name}' not found in '{}'", league.name))?]
        } else {
            db.list_teams(&league.id).map_err(|e| e.to_string())?
        };
        teams
            .iter()
            .map(|team| db.validate_team_roster_shape(&league, team, positions))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())
    }

    fn today(&self, query: FantasyTodayQuery) -> Result<Self::Today, String> {
        (self.assemble_today)(today_request(query)?).map_err(|error| error.to_string())
    }

    fn readiness(
        &self,
        query: FantasyTodayQuery,
        workflow: Option<Self::Workflow>,
    ) -> Result<Self::Readiness, String> {
        let today = today_request(query)?;
        assemble_fantasy_readiness_using(
            FantasyReadinessAssemblyRequest { today, workflow },
            self.assemble_today,
        )
    }

    fn decision_review(
        &self,
        league_name: Option<&str>,
        limit: usize,
        week: Option<NaiveDate>,
        season: Option<String>,
    ) -> Result<Self::DecisionReview, String> {
        let db = open_existing_fantasy_db()?;
        let league = if let Some(name) = league_name {
            db.list_leagues()
                .map_err(|error| error.to_string())?
                .into_iter()
                .find(|league| league.name == name)
                .ok_or_else(|| format!("fantasy league '{name}' not found"))?
        } else {
            db.get_active_league()
                .map_err(|error| error.to_string())?
                .ok_or_else(|| "no active fantasy league found".to_owned())?
        };
        assemble_fantasy_decision_review(&db, &league, limit, week, season, false)
            .map_err(|error| error.to_string())
    }
}

fn today_request(query: FantasyTodayQuery) -> Result<FantasyTodayAssemblyRequest, String> {
    let mut request = FantasyTodayAssemblyRequest::from_default_paths(
        query.league,
        query.team,
        query.stats_season,
        query.schedule_season,
        query.evaluated_at,
    )
    .map_err(|error| error.to_string())?;
    request.local_date = query
        .date
        .as_deref()
        .map(|value| {
            NaiveDate::parse_from_str(value, "%Y-%m-%d")
                .map_err(|error| format!("invalid date '{value}': {error}"))
        })
        .transpose()?;
    Ok(request)
}

fn open_existing_fantasy_db() -> Result<FantasyDb, String> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "cannot determine home directory".to_string())?;
    let db_path = home.join(".icelines").join("icelines.db");
    if !db_path.is_file() {
        return Err(format!(
            "no local fantasy league database found at {}; create or import a fantasy league first",
            db_path.display()
        ));
    }
    FantasyDb::open_existing_read_only_path(db_path).map_err(|e| e.to_string())
}

fn build_fantasy_daily_missing_cache_view(
    db: &FantasyDb,
    date: NaiveDate,
    season: Season,
    season_type: SeasonType,
    league_name: Option<&str>,
) -> Result<FantasyDailyDeltaView, String> {
    let snapshot = db.league_snapshot(league_name).map_err(|e| e.to_string())?;
    let scheme = Scheme::builtin_named(&snapshot.scoring_scheme).ok_or_else(|| {
        format!(
            "unknown fantasy scoring scheme '{}'",
            snapshot.scoring_scheme
        )
    })?;
    Ok(FantasyDailyDeltaView::from_input(
        FantasyDailyDeltaInput {
            season,
            season_type,
            date,
            league: snapshot.league,
            scoring_scheme: snapshot.scoring_scheme,
            teams: snapshot
                .teams
                .iter()
                .map(|team| FantasyDailyTeamInput {
                    team: team.name.clone(),
                    owner: team.owner.clone(),
                    is_user_team: team.name == snapshot.user_team,
                    roster: team
                        .roster
                        .iter()
                        .map(|roster_key| FantasyDailyPlayerInput {
                            display_name: display_name_from_roster_key(roster_key),
                            roster_key: roster_key.clone(),
                            position: "?".to_string(),
                            line: None,
                        })
                        .collect(),
                })
                .collect(),
            warnings: vec![format!("no cached boxscores found for {date}")],
            source_state: vec![
                SourceState::complete(SourceKind::FantasyImport),
                SourceState::missing(SourceKind::Boxscore),
            ],
        },
        &scheme,
    ))
}

fn build_fantasy_matchup_missing_cache_view(
    db: &FantasyDb,
    date: NaiveDate,
    season: Season,
    season_type: SeasonType,
    league_name: Option<&str>,
) -> Result<FantasyMatchupWeekView, String> {
    let league = if let Some(name) = league_name {
        db.list_leagues()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|league| league.name == name)
            .ok_or_else(|| format!("fantasy league '{name}' not found"))?
    } else {
        db.get_active_league()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "no active fantasy league found".to_string())?
    };
    let snapshot = db
        .league_snapshot(Some(&league.name))
        .map_err(|e| e.to_string())?;
    let (week_start, week_end) = Timeframe::Week.range(date);
    let schedule_rows = db
        .list_matchups(&league.id, week_start)
        .map_err(|e| e.to_string())?;
    let schedule_source = if schedule_rows.is_empty() {
        SourceState::missing(SourceKind::Schedule)
    } else {
        SourceState::complete(SourceKind::Schedule)
    };
    Ok(FantasyMatchupWeekView::from_input(
        FantasyMatchupWeekInput {
            season,
            season_type,
            week_start,
            week_end,
            league: snapshot.league,
            scoring_scheme: snapshot.scoring_scheme,
            team_totals: snapshot
                .teams
                .iter()
                .map(|team| FantasyMatchupTeamTotalInput {
                    team: team.name.clone(),
                    owner: team.owner.clone(),
                    is_user_team: team.name == snapshot.user_team,
                    weekly_points: 0.0,
                    days_scored: 0,
                    rostered_players: team.roster.len() as u16,
                    scored_players: 0,
                })
                .collect(),
            schedule: schedule_rows
                .into_iter()
                .map(|row| FantasyMatchupScheduleInput {
                    matchup_id: Some(row.id),
                    home_team: row.home_team,
                    away_team: row.away_team,
                })
                .collect(),
            warnings: vec![format!(
                "no cached boxscores found for fantasy matchup week starting {week_start}"
            )],
            source_state: vec![
                SourceState::complete(SourceKind::FantasyImport),
                schedule_source,
                SourceState {
                    source: SourceKind::Boxscore,
                    state: Completeness::Unavailable,
                    provenance: None,
                    fetched_at: None,
                    stale_reason: None,
                    message: Some(
                        "one or more matchup-week dates are missing cached boxscores".to_string(),
                    ),
                },
            ],
        },
    ))
}

fn display_name_from_roster_key(roster_key: &str) -> String {
    roster_key
        .split_whitespace()
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn data_root() -> Option<std::path::PathBuf> {
    if let Some(root) = std::env::var_os("ICELINES_DATA_ROOT") {
        return Some(std::path::PathBuf::from(root));
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .map(|home| home.join(".icelines").join("data"))
}
