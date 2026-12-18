//! Bounded, paginated official NHL date-range captures shared by CLI and web.
use crate::nhl_api::NhlApiClient;
use anyhow::{bail, ensure, Context, Result};
use chrono::{Datelike, NaiveDate, Utc};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path};

pub use icelines_source_contract::date_range::{
    current_roster_path, CapturedSource, CurrentRosterCapture, DateRangeCapture, DateRangeQuery,
    METHOD,
};
use icelines_source_contract::date_range::{
    roster_ids, CaptureResponse, DateRangeProvider, GameScoring,
};

/// Existing NHL capture storage and refresh implementation.
pub struct NhlDateRangeProvider;

impl DateRangeProvider for NhlDateRangeProvider {
    fn load_date_range(&self, root: &Path, query: &DateRangeQuery) -> Result<DateRangeCapture> {
        load(root, query)
    }

    fn load_current_roster(&self, root: &Path, team: &str) -> Result<CurrentRosterCapture> {
        load_current_roster(root, team)
    }

    fn refresh_date_range<'a>(
        &'a self,
        root: &'a Path,
        query: &'a DateRangeQuery,
    ) -> CaptureResponse<'a, DateRangeCapture> {
        Box::pin(refresh(root, query))
    }

    fn refresh_current_roster<'a>(
        &'a self,
        root: &'a Path,
        team: &'a str,
    ) -> CaptureResponse<'a, CurrentRosterCapture> {
        Box::pin(refresh_current_roster(root, team))
    }
}

pub fn load_current_roster(root: &Path, team: &str) -> Result<CurrentRosterCapture> {
    let bytes = std::fs::read(current_roster_path(root, team)?).context(
        "current-roster evidence unavailable; use Refresh data & run or --refresh to capture it",
    )?;
    let capture: CurrentRosterCapture = serde_json::from_slice(&bytes)?;
    capture.validate(team)?;
    Ok(capture)
}
pub async fn refresh_current_roster(root: &Path, team: &str) -> Result<CurrentRosterCapture> {
    let path = current_roster_path(root, team)?;
    let lock_root = root.parent().unwrap_or(root).to_owned();
    let _guard = tokio::task::spawn_blocking(move || {
        crate::fetch_lock::acquire(&lock_root, std::time::Duration::from_secs(1))
    })
    .await??;
    let client = NhlApiClient::production();
    let mut sources = Vec::new();
    tokio::time::timeout(
        std::time::Duration::from_secs(90),
        source(
            &client,
            format!("https://api-web.nhle.com/v1/roster/{team}/current"),
            &mut sources,
        ),
    )
    .await
    .context("current-roster refresh exceeded its 90-second deadline")??;
    let source = sources.pop().context("current-roster source missing")?;
    let capture = CurrentRosterCapture {
        schema_version: 1,
        team: team.into(),
        fetched_at: Utc::now().to_rfc3339(),
        player_ids: roster_ids(&source.body)?,
        source,
    };
    capture.validate(team)?;
    crate::atomic_write::write_json_atomic(&path, &capture)?;
    Ok(capture)
}
pub fn load(root: &Path, query: &DateRangeQuery) -> Result<DateRangeCapture> {
    query.validate()?;
    let bytes = std::fs::read(query.path(root)).context(
        "date range is not cached; use Refresh data or icelines query date-range --refresh",
    )?;
    let capture: DateRangeCapture = serde_json::from_slice(&bytes)?;
    capture.validate(query)?;
    Ok(capture)
}
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
async fn source(
    client: &NhlApiClient,
    url: String,
    sources: &mut Vec<CapturedSource>,
) -> Result<serde_json::Value> {
    let bytes = client.fetch_source_bytes(&url).await?;
    let value = serde_json::from_slice(&bytes)?;
    sources.push(CapturedSource {
        url,
        sha256: format!("{:x}", Sha256::digest(&bytes)),
        body: String::from_utf8(bytes)?,
    });
    Ok(value)
}
fn season_year(date: NaiveDate) -> i32 {
    date.year() - i32::from(date.month() < 7)
}

pub async fn refresh(root: &Path, query: &DateRangeQuery) -> Result<DateRangeCapture> {
    query.validate()?;
    let lock_root = root.parent().unwrap_or(root).to_owned();
    let _guard = tokio::task::spawn_blocking(move || {
        crate::fetch_lock::acquire(&lock_root, std::time::Duration::from_secs(1))
    })
    .await??;
    let capture = tokio::time::timeout(std::time::Duration::from_secs(180), acquire(query))
        .await
        .context("date-range capture exceeded its three-minute deadline")??;
    // Only a fully validated capture can replace a previous successful one.
    capture.validate(query)?;
    let path = query.path(root);
    std::fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&temp, serde_json::to_vec_pretty(&capture)?)?;
    std::fs::rename(temp, path)?;
    Ok(capture)
}
async fn acquire(query: &DateRangeQuery) -> Result<DateRangeCapture> {
    let client = NhlApiClient::production();
    acquire_from(
        &client,
        query,
        "https://api.nhle.com/stats/rest/en",
        "https://api-web.nhle.com/v1",
    )
    .await
}
async fn acquire_from(
    client: &NhlApiClient,
    query: &DateRangeQuery,
    stats_base: &str,
    web_base: &str,
) -> Result<DateRangeCapture> {
    let mut sources = Vec::new();
    let mut expected = BTreeSet::new();
    let mut team_id = None;
    for year in season_year(query.date_from)..=season_year(query.date_to) {
        let schedule = source(
            client,
            format!(
                "{web_base}/club-schedule-season/{}/{}{}",
                query.team,
                year,
                year + 1
            ),
            &mut sources,
        )
        .await?;
        let games = schedule["games"]
            .as_array()
            .context("missing schedule games")?;
        for g in games {
            for side in ["homeTeam", "awayTeam"] {
                if g[side]["abbrev"].as_str() == Some(&query.team) {
                    let id = g[side]["id"].as_u64().context("missing team ID")?;
                    ensure!(
                        team_id.is_none() || team_id == Some(id),
                        "team ID changed across seasons; query each identity separately"
                    );
                    team_id = Some(id);
                }
            }
            let date: NaiveDate = g["gameDate"]
                .as_str()
                .context("missing game date")?
                .parse()?;
            if date >= query.date_from
                && date <= query.date_to
                && g["gameType"].as_u64() == Some(u64::from(query.game_type))
            {
                ensure!(
                    matches!(g["gameState"].as_str(), Some("OFF" | "FINAL")),
                    "game {} on {date} is not final; retry when official stats are complete",
                    g["id"]
                );
                expected.insert(g["id"].as_u64().context("missing game ID")?);
            }
        }
    }
    let id = team_id.context("team not found in official season schedules")?;
    let teams = source(
        client,
        format!("{stats_base}/team?cayenneExp=id={id}"),
        &mut sources,
    )
    .await?;
    let franchise_id = teams["data"]
        .as_array()
        .and_then(|rows| match rows.as_slice() {
            [team] if team["id"].as_u64() == Some(id) => team["franchiseId"].as_u64(),
            _ => None,
        })
        .context("NHL team lookup did not identify one franchise for the scheduled team")?;
    let expression = format!(
        r#"franchiseId={franchise_id} and gameDate<="{} 23:59:59" and gameDate>="{}" and gameTypeId={}"#,
        query.date_to, query.date_from, query.game_type
    );
    let sort = encode(
        r#"[{"property":"gameId","direction":"ASC"},{"property":"playerId","direction":"ASC"}]"#,
    );
    let mut games = Vec::new();
    let mut total = None;
    loop {
        ensure!(games.len() < 100_000, "date-range row limit exceeded");
        let url = format!("{stats_base}/skater/summary?isAggregate=false&isGame=true&sort={sort}&start={}&limit=100&cayenneExp={}",games.len(),encode(&expression));
        let page = source(client, url, &mut sources).await?;
        let count = page["total"]
            .as_u64()
            .context("missing NHL pagination total")? as usize;
        ensure!(
            total.is_none() || total == Some(count),
            "NHL total changed during pagination; retry capture"
        );
        total = Some(count);
        let rows: Vec<GameScoring> = serde_json::from_value(page["data"].clone())?;
        if rows.is_empty() && games.len() != count {
            bail!("NHL returned an incomplete page");
        }
        games.extend(rows);
        ensure!(
            games.len() <= count,
            "NHL returned more records than reported"
        );
        if games.len() == count {
            break;
        }
    }
    let capture = DateRangeCapture {
        schema_version: 1,
        query: query.clone(),
        fetched_at: Utc::now().to_rfc3339(),
        game_ids: expected,
        games,
        sources,
    };
    capture.validate(query)?;
    Ok(capture)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn date_range_current_roster_replay_rejects_incomplete_and_tampered_membership() {
        let body =
            serde_json::json!({"forwards":[{"id":1}],"defensemen":[{"id":2}],"goalies":[{"id":3}]})
                .to_string();
        let mut c = CurrentRosterCapture {
            schema_version: 1,
            team: "AAA".into(),
            fetched_at: "2026-11-12T15:00:00Z".into(),
            player_ids: BTreeSet::from([1, 2, 3]),
            source: CapturedSource {
                url: "https://api-web.nhle.com/v1/roster/AAA/current".into(),
                sha256: format!("{:x}", Sha256::digest(body.as_bytes())),
                body,
            },
        };
        let root = tempfile::tempdir().unwrap();
        crate::atomic_write::write_json_atomic(
            &current_roster_path(root.path(), "AAA").unwrap(),
            &c,
        )
        .unwrap();
        assert_eq!(
            load_current_roster(root.path(), "AAA")
                .unwrap()
                .player_ids
                .len(),
            3
        );
        c.player_ids.remove(&1);
        assert!(c.validate("AAA").is_err());
        assert!(roster_ids(r#"{"forwards":[{"id":1}]}"#).is_err());
        assert!(current_roster_path(root.path(), "../").is_err());
    }
    #[tokio::test]
    async fn date_range_paginates_reconciles_and_replays_capture() {
        use httpmock::{Method::GET, MockServer};
        use serde_json::json;
        let server = MockServer::start_async().await;
        let q = DateRangeQuery {
            team: "AAA".into(),
            date_from: "2026-10-01".parse().unwrap(),
            date_to: "2026-11-01".parse().unwrap(),
            game_type: 2,
        };
        let schedule = server.mock_async(|when,then| {
            when.method(GET).path("/club-schedule-season/AAA/20262027");
            then.json_body(json!({"games":[{"id":2026020001_u64,"gameDate":"2026-10-05","gameType":2,"gameState":"OFF","homeTeam":{"abbrev":"AAA","id":9001},"awayTeam":{"abbrev":"BBB","id":9002}}]}));
        }).await;
        let team = server
            .mock_async(|when, then| {
                when.method(GET)
                    .path("/team")
                    .query_param("cayenneExp", "id=9001");
                then.json_body(json!({"data": [{"id": 9001, "franchiseId": 71}]}));
            })
            .await;
        let row = |id: u32| json!({"playerId":id,"skaterFullName":format!("Player {id}"),"positionCode":"C","teamAbbrev":"AAA","gameId":2026020001_u64,"gameDate":"2026-10-05","gamesPlayed":1,"goals":1,"assists":1,"points":2,"evPoints":1,"ppPoints":1,"shPoints":0});
        let first = server
            .mock_async(|when, then| {
                when.method(GET)
                    .path("/skater/summary")
                    .query_param("start", "0")
                    .query_param("isGame", "true")
                    .query_param(
                        "cayenneExp",
                        r#"franchiseId=71 and gameDate<="2026-11-01 23:59:59" and gameDate>="2026-10-01" and gameTypeId=2"#,
                    );
                then.json_body(json!({"total":2,"data":[row(1)]}));
            })
            .await;
        let second = server
            .mock_async(|when, then| {
                when.method(GET)
                    .path("/skater/summary")
                    .query_param("start", "1");
                then.json_body(json!({"total":2,"data":[row(2)]}));
            })
            .await;
        let c = acquire_from(
            &NhlApiClient::new(server.base_url(), server.base_url()),
            &q,
            &server.base_url(),
            &server.base_url(),
        )
        .await
        .unwrap();
        assert_eq!(c.games.len(), 2);
        assert_eq!(c.sources.len(), 4);
        team.assert_async().await;
        assert_eq!(c.game_ids.len(), 1);
        schedule.assert_async().await;
        first.assert_async().await;
        second.assert_async().await;
        let dir = tempfile::tempdir().unwrap();
        crate::atomic_write::write_json_atomic(&q.path(dir.path()), &c).unwrap();
        assert_eq!(load(dir.path(), &q).unwrap().games.len(), 2);
        let mut bad = c.clone();
        bad.game_ids.insert(2026020002);
        assert!(bad.validate(&q).is_err());
        let mut bad = c;
        bad.sources[0].body.push(' ');
        assert!(bad.validate(&q).is_err());
    }
    #[test]
    fn date_range_query_validation_and_season_boundary() {
        let mut q = DateRangeQuery {
            team: "BOS".into(),
            date_from: "2026-02-28".parse().unwrap(),
            date_to: "2026-11-11".parse().unwrap(),
            game_type: 2,
        };
        assert!(q.validate().is_ok());
        assert_eq!(season_year(q.date_from), 2025);
        assert_eq!(season_year(q.date_to), 2026);
        q.team = "../".into();
        assert!(q.validate().is_err());
        q.team = "BOS".into();
        q.date_from = q.date_to.succ_opt().unwrap();
        assert!(q.validate().is_err());
    }
}
