use crate::state::WebState;
use crate::templates::{PlayoffsRoundView, PlayoffsSeriesView, PlayoffsTemplate};
use askama::Template;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use icelines_query_contract::playoffs::{PlayoffsBracketInput, PlayoffsRoundRow, PlayoffsSeriesRow, PlayoffsView};
use icelines_query_contract::season::Season;
use icelines_query_contract::season_stats::SeasonType;
use icelines_query_contract::view_context::{ViewContext, ViewWindow};

pub(super) struct PlayoffsResult {
    pub(super) active_label: String,
    pub(super) season_pretty: String,
    pub(super) source_label: String,
    pub(super) rounds: Vec<PlayoffsRoundView>,
    pub(super) empty: bool,
    pub(super) fetch_error: Option<String>,
}

#[derive(Debug, serde::Serialize)]
struct PlayoffsMeta {
    season: String,
    source: String,
    empty: bool,
    round_count: usize,
    series_count: usize,
    source_error: Option<String>,
}

pub async fn get_playoffs(State(state): State<WebState>) -> Response {
    let result = build_playoffs_result(&state).await;
    let tmpl = PlayoffsTemplate {
        active_label: result.active_label,
        season_pretty: result.season_pretty,
        source_label: result.source_label,
        rounds: result.rounds,
        empty: result.empty,
        fetch_error: result.fetch_error,
    };
    match tmpl.render() {
        Ok(html) => Html(html).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Html(format!("template render failed: {e}")),
        )
            .into_response(),
    }
}

pub async fn get_playoffs_json(State(state): State<WebState>) -> Response {
    let result = build_playoffs_result(&state).await;
    let round_count = result.rounds.len();
    let series_count = result.rounds.iter().map(|r| r.series.len()).sum();
    crate::api::json_data_meta(
        "playoffs",
        result.rounds,
        PlayoffsMeta {
            season: result.season_pretty,
            source: result.source_label,
            empty: result.empty,
            round_count,
            series_count,
            source_error: result.fetch_error,
        },
    )
}

pub(super) async fn build_playoffs_result(state: &WebState) -> PlayoffsResult {
    let (active_label, season_str, season, season_type) = {
        let cfg = state.config.read().await;
        (
            cfg.active_label.clone(),
            cfg.active_season.clone(),
            cfg.active_season
                .parse::<u32>()
                .map(Season)
                .unwrap_or(Season(0)),
            SeasonType::parse_lossy(&cfg.active_season_type),
        )
    };

    // 1. Try bundled (instant, historical seasons).
    let bundled = state.calendar().bundled_playoffs(&season_str);

    let (bracket, source_label, fetch_error) = if let Some(bracket) = bundled {
        (
            PlayoffsBracketInput::from(bracket),
            "historical bundle".to_owned(),
            None,
        )
    } else {
        // 2. Fall back to the live API. The playoff endpoint takes
        //    the second year of the season (2026 for 25-26).
        let year: u16 = season_str
            .get(4..8)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if year == 0 {
            (
                PlayoffsBracketInput { rounds: Vec::new() },
                "—".to_owned(),
                Some(format!(
                    "Cannot derive playoff year from season '{season_str}'"
                )),
            )
        } else {
            match state.calendar().live_playoffs(year).await {
                Ok(bracket) => (
                    PlayoffsBracketInput::from(bracket),
                    format!("live · /v1/playoff-bracket/{year}"),
                    None,
                ),
                Err(e) => (
                    PlayoffsBracketInput { rounds: Vec::new() },
                    "—".to_owned(),
                    Some(e.to_string()),
                ),
            }
        }
    };

    let view = PlayoffsView::from_bracket(
        ViewContext::new(ViewWindow::new(season, season_type)),
        season_str,
        source_label,
        bracket,
    );

    PlayoffsResult {
        active_label,
        season_pretty: view.season_pretty,
        source_label: view.source_label,
        rounds: view.rounds.iter().map(playoffs_round_from_view).collect(),
        empty: view.empty,
        fetch_error,
    }
}

fn playoffs_round_from_view(round: &PlayoffsRoundRow) -> PlayoffsRoundView {
    PlayoffsRoundView {
        round_number: round.round_number,
        label: round.label.clone(),
        series: round.series.iter().map(playoffs_series_from_view).collect(),
    }
}

fn playoffs_series_from_view(series: &PlayoffsSeriesRow) -> PlayoffsSeriesView {
    PlayoffsSeriesView {
        top_abbrev: series.top_abbrev.clone(),
        top_name: series.top_name.clone(),
        top_wins: series.top_wins,
        bottom_abbrev: series.bottom_abbrev.clone(),
        bottom_name: series.bottom_name.clone(),
        bottom_wins: series.bottom_wins,
        summary: series.summary.clone(),
        is_complete: series.is_complete,
        conference: series.conference.clone(),
    }
}
