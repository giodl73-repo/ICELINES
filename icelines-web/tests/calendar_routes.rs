use std::sync::Arc;

use axum::{body::Body, http::Request};
use icelines_source_contract::{
    calendar::{CalendarProvider, CalendarResponse},
    playoff_bracket::PlayoffBracket,
    schedule::ScheduledGame,
    standings::TeamStandingInput,
};
mod support;
use icelines_web::WebState;
use support::router;
use serde_json::Value;
use tower::ServiceExt;

struct FixtureCalendar;

impl CalendarProvider for FixtureCalendar {
    fn today_schedule(&self) -> CalendarResponse<'_, Vec<ScheduledGame>> {
        Box::pin(async { Err("today fixture".into()) })
    }

    fn date_schedule<'a>(&'a self, date: &'a str) -> CalendarResponse<'a, Vec<ScheduledGame>> {
        Box::pin(async move { Err(format!("date fixture {date}")) })
    }

    fn team_schedule<'a>(
        &'a self,
        team: &'a str,
        season: &'a str,
    ) -> CalendarResponse<'a, Vec<ScheduledGame>> {
        Box::pin(async move { Err(format!("team fixture {team} {season}")) })
    }

    fn standings(&self) -> CalendarResponse<'_, Vec<TeamStandingInput>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn bundled_playoffs(&self, season: &str) -> Option<PlayoffBracket> {
        Some(PlayoffBracket {
            season: season.into(),
            current_round: None,
            rounds: Vec::new(),
        })
    }

    fn live_playoffs(&self, year: u16) -> CalendarResponse<'_, PlayoffBracket> {
        Box::pin(async move { Err(format!("live fixture {year}")) })
    }
}

async fn calendar_json(uri: &str) -> Value {
    let state = WebState {
        calendar_provider: Some(Arc::new(FixtureCalendar)),
        ..WebState::new()
    };
    let request = Request::builder().uri(uri).body(Body::empty()).unwrap();
    let response = router(state).oneshot(request).await.unwrap();
    assert_eq!(response.status(), 200);
    let bytes = axum::body::to_bytes(response.into_body(), 65_536)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn schedule_uses_the_injected_provider_and_prefers_team_over_date() {
    let date = calendar_json("/api/v1/schedule?date=2026-04-15").await;
    assert_eq!(date["meta"]["source_error"], "date fixture 2026-04-15");

    let team = calendar_json("/api/v1/schedule?team=edm&date=2026-04-15").await;
    assert!(team["meta"]["source_error"]
        .as_str()
        .unwrap()
        .starts_with("team fixture EDM "));
    assert!(team["meta"]["active_date"].is_null());
}

#[tokio::test]
async fn playoffs_prefers_the_provider_bundle_to_the_live_request() {
    let bracket = calendar_json("/api/v1/playoffs").await;
    assert_eq!(bracket["meta"]["source"], "historical bundle");
    assert!(bracket["meta"]["source_error"].is_null());
}
