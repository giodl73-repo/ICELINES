//! Shared date-window and roster capture records and provider interface.

use anyhow::{anyhow, ensure, Context, Result};
use chrono::{Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameScoring {
    pub player_id: u32,
    pub skater_full_name: String,
    pub position_code: String,
    pub team_abbrev: String,
    pub game_id: u64,
    pub game_date: NaiveDate,
    pub games_played: u32,
    pub goals: u32,
    pub assists: u32,
    pub points: u32,
    pub ev_points: u32,
    pub pp_points: u32,
    pub sh_points: u32,
}

pub const METHOD: &str = "Inclusive NHL game dates; only games played for the selected team. Regular season and playoffs remain separate. EV points are official NHL evPoints (all even-strength situations, including 3-on-3 and 4-on-4), not 5-on-5 only. Competition ranks share ties and are recalculated among selected players. P/G and EVP/G use each player's games in this window. Roster filters use the separately dated official current-roster capture; players outside it may have departed or been assigned elsewhere.";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DateRangeQuery {
    pub team: String,
    pub date_from: NaiveDate,
    pub date_to: NaiveDate,
    pub game_type: u8,
}
impl DateRangeQuery {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.team.len() == 3 && self.team.bytes().all(|c| c.is_ascii_uppercase()),
            "team must be a three-letter NHL abbreviation"
        );
        ensure!(
            self.date_from <= self.date_to,
            "start date must be on or before end date"
        );
        ensure!(
            (self.date_to - self.date_from).num_days() <= 1096,
            "date range is limited to three years per capture"
        );
        ensure!(
            self.date_to < Utc::now().date_naive(),
            "end date must be a completed NHL game date before today (UTC)"
        );
        ensure!(
            self.date_from.year() >= 1917,
            "NHL game dates begin in 1917"
        );
        ensure!(
            matches!(self.game_type, 2 | 3),
            "game type must be regular or playoff"
        );
        Ok(())
    }
    pub fn path(&self, root: &Path) -> PathBuf {
        root.join("date-ranges").join(format!(
            "{}-{}-{}-{}.json",
            self.team, self.date_from, self.date_to, self.game_type
        ))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapturedSource {
    pub url: String,
    pub sha256: String,
    /// Exact captured bytes as UTF-8, preserving reproducibility without a live API.
    pub body: String,
}

/// Membership at capture time, independently dated from the historical query.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurrentRosterCapture {
    pub schema_version: u32,
    pub team: String,
    pub fetched_at: String,
    pub player_ids: BTreeSet<u32>,
    pub source: CapturedSource,
}
fn validate_team(team: &str) -> Result<()> {
    ensure!(
        team.len() == 3 && team.bytes().all(|c| c.is_ascii_uppercase()),
        "team must be a three-letter NHL abbreviation"
    );
    Ok(())
}
pub fn current_roster_path(root: &Path, team: &str) -> Result<PathBuf> {
    validate_team(team)?;
    Ok(root.join("current-rosters").join(format!("{team}.json")))
}
pub fn roster_ids(body: &str) -> Result<BTreeSet<u32>> {
    let roster: serde_json::Value = serde_json::from_str(body)?;
    let mut ids = BTreeSet::new();
    for group in ["forwards", "defensemen", "goalies"] {
        for player in roster[group]
            .as_array()
            .with_context(|| format!("current roster is missing {group}"))?
        {
            let id = u32::try_from(
                player["id"]
                    .as_u64()
                    .context("roster player is missing an ID")?,
            )?;
            ensure!(ids.insert(id), "duplicate player in current roster");
        }
    }
    ensure!(!ids.is_empty(), "current roster is empty");
    Ok(ids)
}
impl CurrentRosterCapture {
    pub fn validate(&self, team: &str) -> Result<()> {
        validate_team(team)?;
        ensure!(
            self.schema_version == 1 && self.team == team,
            "current-roster capture context mismatch"
        );
        ensure!(
            self.source.url == format!("https://api-web.nhle.com/v1/roster/{team}/current"),
            "current-roster source mismatch"
        );
        ensure!(
            self.source.sha256 == format!("{:x}", Sha256::digest(self.source.body.as_bytes())),
            "current-roster source digest mismatch"
        );
        ensure!(
            self.player_ids == roster_ids(&self.source.body)?,
            "current-roster membership does not match source"
        );
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateRangeCapture {
    pub schema_version: u32,
    pub query: DateRangeQuery,
    pub fetched_at: String,
    pub game_ids: BTreeSet<u64>,
    pub games: Vec<GameScoring>,
    pub sources: Vec<CapturedSource>,
}
impl DateRangeCapture {
    pub fn validate(&self, query: &DateRangeQuery) -> Result<()> {
        ensure!(
            self.schema_version == 1 && self.query == *query,
            "capture schema or query mismatch"
        );
        validate_scoring_window(query.date_from, query.date_to, query.game_type)
            .map_err(|error| anyhow!(error))?;
        validate_scoring_rows(
            &self.games,
            &query.team,
            query.date_from,
            query.date_to,
            query.game_type,
        )
        .map_err(|error| anyhow!(error))?;
        let present: BTreeSet<_> = self.games.iter().map(|g| g.game_id).collect();
        ensure!(
            present == self.game_ids,
            "NHL scoring coverage does not match the completed schedule"
        );
        ensure!(!self.sources.is_empty(), "capture has no source evidence");
        for s in &self.sources {
            ensure!(
                format!("{:x}", Sha256::digest(s.body.as_bytes())) == s.sha256,
                "source digest mismatch"
            );
        }
        Ok(())
    }
}
/// Validate the limits shared by capture validation and scoring.
pub fn validate_scoring_window(
    from: NaiveDate,
    to: NaiveDate,
    game_type: u8,
) -> Result<(), String> {
    if from > to {
        return Err("start date must be on or before end date".into());
    }
    if !matches!(game_type, 2 | 3) {
        return Err("game type must be regular or playoff".into());
    }
    Ok(())
}

/// Validate the per-game payload before any aggregation.
pub fn validate_scoring_rows(
    games: &[GameScoring],
    team: &str,
    from: NaiveDate,
    to: NaiveDate,
    game_type: u8,
) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for g in games {
        if g.team_abbrev != team
            || g.game_date < from
            || g.game_date > to
            || g.game_id / 10000 % 100 != u64::from(game_type)
            || g.games_played != 1
        {
            return Err("source row is outside requested team/date/game-type scope".into());
        }
        if !seen.insert((g.game_id, g.player_id)) {
            return Err("duplicate player/game record".into());
        }
        if g.points != g.goals + g.assists || g.points != g.ev_points + g.pp_points + g.sh_points {
            return Err("source scoring breakdown does not reconcile".into());
        }
    }
    Ok(())
}

pub type CaptureResponse<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

pub trait DateRangeProvider: Send + Sync {
    fn load_date_range(&self, root: &Path, query: &DateRangeQuery) -> Result<DateRangeCapture>;
    fn load_current_roster(&self, root: &Path, team: &str) -> Result<CurrentRosterCapture>;
    fn refresh_date_range<'a>(
        &'a self,
        root: &'a Path,
        query: &'a DateRangeQuery,
    ) -> CaptureResponse<'a, DateRangeCapture>;
    fn refresh_current_roster<'a>(
        &'a self,
        root: &'a Path,
        team: &'a str,
    ) -> CaptureResponse<'a, CurrentRosterCapture>;
}
