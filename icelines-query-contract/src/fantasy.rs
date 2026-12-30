//! Local fantasy inputs and projections shared by the HTTP and storage adapters.

use chrono::{DateTime, NaiveDate, Utc};
use icelines_domain_kit::{season::Season, season_stats::SeasonType, teams::Position};
use std::collections::{BTreeMap, HashMap};

/// A full fantasy league snapshot: league metadata, user team, teams, and rosters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FantasyLeagueSnapshot {
    pub league: String,
    pub user_team: String,
    pub scoring_scheme: String,
    pub roster_shape: String,
    pub teams: Vec<FantasyTeamSnapshot>,
}

/// One team plus its normalized roster names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FantasyTeamSnapshot {
    pub name: String,
    pub owner: String,
    pub roster: Vec<String>,
}

impl FantasyLeagueSnapshot {
    pub fn all_rostered(&self) -> Vec<String> {
        self.teams
            .iter()
            .flat_map(|team| team.roster.iter().cloned())
            .collect()
    }

    pub fn user_rostered(&self) -> Vec<String> {
        self.teams
            .iter()
            .find(|team| team.name == self.user_team)
            .map(|team| team.roster.clone())
            .unwrap_or_default()
    }
}

pub struct FantasyTodayQuery {
    pub league: Option<String>,
    pub team: Option<String>,
    pub stats_season: String,
    pub schedule_season: u32,
    pub evaluated_at: DateTime<Utc>,
    pub date: Option<String>,
}

pub trait FantasyReader: Send + Sync {
    type Daily;
    type Matchup;
    type RosterShape;
    type Today;
    type Readiness;
    type Workflow;
    type DecisionReview;

    fn league_snapshot(&self, league: Option<&str>) -> Result<FantasyLeagueSnapshot, String>;
    fn remaining_games(&self, season: Season) -> HashMap<String, u32>;
    fn daily(
        &self,
        date: NaiveDate,
        season: Season,
        season_type: SeasonType,
        league: Option<&str>,
    ) -> Result<Self::Daily, String>;
    fn matchup(
        &self,
        date: NaiveDate,
        season: Season,
        season_type: SeasonType,
        league: Option<&str>,
    ) -> Result<Self::Matchup, String>;
    fn roster_shape(
        &self,
        league: Option<&str>,
        team: Option<&str>,
        positions: &BTreeMap<String, Vec<Position>>,
    ) -> Result<Vec<Self::RosterShape>, String>;
    fn today(&self, query: FantasyTodayQuery) -> Result<Self::Today, String>;
    fn readiness(
        &self,
        query: FantasyTodayQuery,
        workflow: Option<Self::Workflow>,
    ) -> Result<Self::Readiness, String>;
    fn decision_review(
        &self,
        league: Option<&str>,
        limit: usize,
        week: Option<NaiveDate>,
        season: Option<String>,
    ) -> Result<Self::DecisionReview, String>;
}
