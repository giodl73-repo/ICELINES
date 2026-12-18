use crate::state::WebState;
use crate::templates::{LeaderRow, LeadersTemplate, RecoveryLink, TemplateWarning};
use askama::Template;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use icelines_core::identity::PlayerId;
use icelines_core::model::{Position, Season};
use icelines_core::season_stats::SeasonType;
use icelines_core::view_model::context::RecoveryActionKind;
use icelines_core::{
    Completeness, EmptyKind, EmptyState, LeaderKind, LeadersView, MetricCell, MetricUnit,
    MetricValue, RecoveryAction, SemanticToken, SortDirection, SortKey as VmSortKey, SortState,
    SourceKind, SourceState, StatKey, TeamAbbr, ValuePrecision, ViewContext, ViewWarning,
    ViewWindow, WarningKind,
};
use serde::{de::Error as _, Deserialize, Deserializer};
use std::{fmt::Display, str::FromStr};

/// HTML number inputs submit an empty string when left blank. Treat that as
/// an absent optional value instead of rejecting the entire query string.
pub(super) fn deserialize_optional_number<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr,
    T::Err: Display,
{
    let value = String::deserialize(deserializer)?;
    let value = value.trim();
    if value.is_empty() {
        Ok(None)
    } else {
        value.parse().map(Some).map_err(D::Error::custom)
    }
}

/// Query params accepted by `/leaders`. King.2.2 added
/// `sort`/`pos`/`top`; King.2.3 adds `filter` (repeatable).
///
/// `filter` uses the shared Vec-preserving URL extractor because the default
/// `Query<HashMap>` collapses repeated `?filter=` keys into
/// one — silent data loss per the spec's wire-contract
/// review.
#[derive(Debug, Deserialize, Default)]
pub struct LeadersQuery {
    #[serde(default, rename = "bio-column")]
    pub bio_column: crate::query_bio::BioColumn,
    #[serde(default)]
    pub roster: Option<String>,
    #[serde(default)]
    pub team: Option<String>,
    #[serde(default)]
    pub order: Option<String>,
    #[serde(default, rename = "then")]
    pub then_by: Option<String>,
    #[serde(default)]
    pub format: Option<String>,
    #[serde(
        default,
        rename = "date-from",
        deserialize_with = "deserialize_optional_number"
    )]
    pub date_from: Option<chrono::NaiveDate>,
    #[serde(
        default,
        rename = "date-to",
        deserialize_with = "deserialize_optional_number"
    )]
    pub date_to: Option<chrono::NaiveDate>,

    /// Sort key: `points` (default), `goals`, `assists`, `gp`,
    /// `ppg`. Aliases `g`/`a`/`p` accepted.
    #[serde(default)]
    pub sort: Option<String>,
    /// Position filter: `C`, `LW`, `RW`, `D`, `F` (forwards),
    /// `G` (goalies — empty for now since /leaders is skaters
    /// only; King.5 has /goalies). Case-insensitive.
    #[serde(default)]
    pub pos: Option<String>,
    /// Top-N rows to render. Default 20, clamped 1..=500.
    #[serde(default)]
    pub top: Option<usize>,
    #[serde(
        default,
        rename = "rank-from",
        deserialize_with = "deserialize_optional_number"
    )]
    pub rank_from: Option<usize>,
    #[serde(
        default,
        rename = "rank-to",
        deserialize_with = "deserialize_optional_number"
    )]
    pub rank_to: Option<usize>,
    #[serde(default, rename = "points-mode")]
    pub points_mode: icelines_query_contract::points::PointsMode,

    // Sasq.9 — bio filters. All optional. Empty = no constraint.
    // The dashes-vs-underscores split on `?age-min=` happens
    // because serde_urlencoded normalizes `-` → `_` for field
    // matching when we use serde(rename) below.
    #[serde(
        default,
        rename = "age-min",
        deserialize_with = "deserialize_optional_number"
    )]
    pub age_min: Option<u32>,
    #[serde(
        default,
        rename = "age-max",
        deserialize_with = "deserialize_optional_number"
    )]
    pub age_max: Option<u32>,
    #[serde(
        default,
        rename = "birth-year-min",
        deserialize_with = "deserialize_optional_number"
    )]
    pub birth_year_min: Option<u16>,
    #[serde(
        default,
        rename = "birth-year-max",
        deserialize_with = "deserialize_optional_number"
    )]
    pub birth_year_max: Option<u16>,
    #[serde(
        default,
        rename = "draft-min",
        deserialize_with = "deserialize_optional_number"
    )]
    pub draft_year_min: Option<u16>,
    #[serde(
        default,
        rename = "draft-max",
        deserialize_with = "deserialize_optional_number"
    )]
    pub draft_year_max: Option<u16>,
    #[serde(
        default,
        rename = "height-min",
        deserialize_with = "deserialize_optional_number"
    )]
    pub height_min: Option<u32>, // inches
    #[serde(
        default,
        rename = "height-max",
        deserialize_with = "deserialize_optional_number"
    )]
    pub height_max: Option<u32>,
    #[serde(
        default,
        rename = "weight-min",
        deserialize_with = "deserialize_optional_number"
    )]
    pub weight_min: Option<u32>, // pounds
    #[serde(
        default,
        rename = "weight-max",
        deserialize_with = "deserialize_optional_number"
    )]
    pub weight_max: Option<u32>,
    /// Three-letter ISO country code, e.g. "CAN", "USA", "SWE".
    /// Case-insensitive. Matched against bio.birth_country.
    #[serde(default)]
    pub country: Option<String>,
    /// "L" or "R". Case-insensitive. Matched against
    /// bio.shoots_catches.
    #[serde(default)]
    pub shoots: Option<String>,
}

/// Inclusive ranks within the filtered, sorted cohort. The top parameter remains
/// the default page size; explicit rank bounds take precedence over it.
fn rank_window(q: &LeadersQuery) -> Result<(usize, usize), Response> {
    let start = q.rank_from.unwrap_or(1);
    let end = q
        .rank_to
        .unwrap_or_else(|| start.saturating_add(q.top.unwrap_or(20).clamp(1, 500) - 1));
    if start == 0 || end < start || end - start >= 500 || end > u32::MAX as usize {
        return Err((StatusCode::BAD_REQUEST, "Choose a start rank of at least 1 and an end rank at or above it, with at most 500 rows per range.").into_response());
    }
    Ok((start, end))
}

/// Sort key parsed from the `?sort=` param. Stable PascalCase
/// for use in template (`{% if active_sort == "Points" %}`).
///
/// UX.C — added every column the table renders so each header
/// is a sortable link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Points,
    Goals,
    Assists,
    Games,
    PointsPerGame,
    PlusMinus,
    Pim,
    Shots,
    ShootingPct,
    Hits,
    Blocks,
    FaceoffPct,
    PowerPlayPoints,
    // Sasq.5 — per-60 rates.
    PointsPer60,
    GoalsPer60,
    AssistsPer60,
    HitsPer60,
    BlocksPer60,
    // Sasq.4 — YoY point delta surfaces.
    Breakout,
    Decline,
}

impl SortKey {
    pub fn from_query(s: Option<&str>) -> Self {
        match s.unwrap_or("").to_ascii_lowercase().as_str() {
            "g" | "goals" => Self::Goals,
            "a" | "assists" => Self::Assists,
            "gp" | "games" => Self::Games,
            "ppg" | "points-per-game" => Self::PointsPerGame,
            "+/-" | "plus-minus" | "plusminus" => Self::PlusMinus,
            "pim" => Self::Pim,
            "sog" | "shots" => Self::Shots,
            "sh%" | "shooting-pct" | "shootingpct" => Self::ShootingPct,
            "hits" => Self::Hits,
            "blk" | "blocks" | "blocked-shots" => Self::Blocks,
            "fow%" | "faceoff" | "faceoff-win-pct" => Self::FaceoffPct,
            "ppp" | "pp-points" | "power-play-points" => Self::PowerPlayPoints,
            "p/60" | "points-per-60" | "p60" => Self::PointsPer60,
            "g/60" | "goals-per-60" | "g60" => Self::GoalsPer60,
            "a/60" | "assists-per-60" | "a60" => Self::AssistsPer60,
            "hits/60" | "h/60" | "hits-per-60" => Self::HitsPer60,
            "blocks/60" | "blk/60" | "blocks-per-60" => Self::BlocksPer60,
            "breakout" | "yoy-up" | "yoy" => Self::Breakout,
            "decline" | "yoy-down" => Self::Decline,
            // p / pts / points / "" / unknown → Points (default)
            _ => Self::Points,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Points => "Points",
            Self::Goals => "Goals",
            Self::Assists => "Assists",
            Self::Games => "Games",
            Self::PointsPerGame => "Points/Game",
            Self::PlusMinus => "+/-",
            Self::Pim => "PIM",
            Self::Shots => "Shots",
            Self::ShootingPct => "SH%",
            Self::Hits => "Hits",
            Self::Blocks => "Blocks",
            Self::FaceoffPct => "FOW%",
            Self::PowerPlayPoints => "PP P",
            Self::PointsPer60 => "P/60",
            Self::GoalsPer60 => "G/60",
            Self::AssistsPer60 => "A/60",
            Self::HitsPer60 => "Hits/60",
            Self::BlocksPer60 => "Blocks/60",
            Self::Breakout => "YoY ▲",
            Self::Decline => "YoY ▼",
        }
    }

    /// Stable URL token for column-header links.
    pub fn url_token(self) -> &'static str {
        match self {
            Self::Points => "points",
            Self::Goals => "goals",
            Self::Assists => "assists",
            Self::Games => "gp",
            Self::PointsPerGame => "ppg",
            Self::PlusMinus => "plus-minus",
            Self::Pim => "pim",
            Self::Shots => "shots",
            Self::ShootingPct => "shooting-pct",
            Self::Hits => "hits",
            Self::Blocks => "blocks",
            Self::FaceoffPct => "faceoff",
            Self::PowerPlayPoints => "ppp",
            Self::PointsPer60 => "p60",
            Self::GoalsPer60 => "g60",
            Self::AssistsPer60 => "a60",
            Self::HitsPer60 => "hits60",
            Self::BlocksPer60 => "blocks60",
            Self::Breakout => "breakout",
            Self::Decline => "decline",
        }
    }

    /// All sort keys, in display order. The leaderboard column
    /// header strip iterates this so adding a variant lights
    /// up a new column without further wiring.
    pub const ALL: &'static [SortKey] = &[
        Self::Games,
        Self::Goals,
        Self::Assists,
        Self::Points,
        Self::PointsPerGame,
        Self::PlusMinus,
        Self::Pim,
        Self::Shots,
        Self::ShootingPct,
        Self::Hits,
        Self::Blocks,
        Self::FaceoffPct,
        Self::PowerPlayPoints,
        Self::PointsPer60,
        Self::GoalsPer60,
        Self::AssistsPer60,
        Self::HitsPer60,
        Self::BlocksPer60,
        Self::Breakout,
        Self::Decline,
    ];
}

/// JSON envelope returned by `/api/v1/leaders`. Per spec
/// "URL & API contract → Response envelope":
///     { schema_version, route, data: [...rows], meta: {...} }
///
/// `data` rows use snake_case keys (spec WIRE-1 contract for
/// non-stat keys: `nhl_id`, `team_abbrev`, ...). The HTML
/// surface and the JSON surface share the same upstream
/// projection (`build_leader_rows`) so KEEL-B1 round-trip is
/// straightforward.
#[derive(Debug, serde::Serialize)]
pub struct LeaderJsonRow {
    pub nhl_id: u32,
    pub name: String,
    pub position: String,
    pub team: String,
    pub team_abbrev: String,
    pub games: u32,
    pub goals: u32,
    pub assists: u32,
    pub ev_goals: Option<u32>,
    pub ev_assists: Option<u32>,
    pub points: u32,
    pub points_per_game: Option<f64>,
}

#[derive(Debug, serde::Serialize)]
pub struct LeadersMeta {
    pub season: String,
    pub season_type: String,
    pub sort: String,
    pub points_mode: icelines_query_contract::points::PointsMode,
    pub position_filter: Option<String>,
    pub active_filters: Vec<String>,
    pub completeness: Completeness,
    pub source_state: Vec<SourceState>,
    pub total: usize,
    pub returned: usize,
    pub top: usize,
    pub empty_state: Option<EmptyState>,
    pub warnings: Vec<ViewWarning>,
    pub moneypuck_source: MoneyPuckSourceAuthority,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MoneyPuckSourceAuthority {
    source: &'static str,
    source_kind: SourceKind,
    state: Completeness,
    coverage_state: &'static str,
    basis: &'static str,
    covered_metrics: Vec<&'static str>,
    blocked_metrics: Vec<&'static str>,
    required_evidence: Vec<&'static str>,
    limitations: Vec<&'static str>,
    label: String,
}

fn leaders_json_error(
    status: StatusCode,
    q: &LeadersQuery,
    season: String,
    season_type: SeasonType,
    raw_filters: Vec<String>,
    error: impl Into<String>,
) -> Response {
    let position_filter = q
        .pos
        .as_deref()
        .map(str::to_ascii_uppercase)
        .filter(|s| !s.is_empty());
    let top = q.top.unwrap_or(20).clamp(1, 500);
    let meta = LeadersMeta {
        points_mode: q.points_mode,
        season,
        season_type: season_type.label().to_owned(),
        sort: SortKey::from_query(q.sort.as_deref())
            .url_token()
            .to_owned(),
        position_filter,
        active_filters: raw_filters,
        completeness: Completeness::Unavailable,
        source_state: vec![SourceState::missing(SourceKind::Roster)],
        total: 0,
        returned: 0,
        top,
        empty_state: Some(EmptyState {
            kind: EmptyKind::BadFilter,
            title: "Unable to load leaders".to_owned(),
            detail: None,
            recovery: Vec::new(),
        }),
        warnings: Vec::new(),
        moneypuck_source: moneypuck_source_authority(),
    };
    crate::api::json_error_meta(status, "leaders", Vec::<LeaderJsonRow>::new(), meta, error)
}

fn moneypuck_source_authority() -> MoneyPuckSourceAuthority {
    MoneyPuckSourceAuthority {
        source: "MoneyPuck skater snapshot",
        source_kind: SourceKind::Snapshot,
        state: Completeness::Partial,
        coverage_state: "optional_snapshot",
        basis: "Skater xG metrics are read only from the optional MoneyPuck snapshot parsed by `fetch money-puck`; missing snapshots produce no values rather than zeros",
        covered_metrics: vec![
            "individual_expected_goals",
            "individual_expected_goals_per_60",
            "on_ice_expected_goals_for",
            "on_ice_expected_goals_against",
            "expected_goals_for_pct",
            "corsi_for_pct",
            "fenwick_for_pct",
        ],
        blocked_metrics: vec![
            "goalie_xga",
            "goalie_gsax",
            "goalie_high_danger_save_pct",
            "skater_high_danger_chance_pct",
            "zone_entries",
            "deployment_recommendations",
        ],
        required_evidence: vec![
            "pinned_moneypuck_skater_csv_fixture",
            "player_identity_join_fixture",
            "snapshot_freshness_metadata",
            "missing_snapshot_non_claim_copy",
        ],
        limitations: vec![
            "optional_snapshot_not_live_fetch_status",
            "skater_on_ice_xga_is_not_goalie_xga",
            "xg_is_not_prediction_or_betting_advice",
            "does_not_cover_high_danger_or_zone_entries",
        ],
        label: "MoneyPuck skater xG: optional snapshot source; goalie xGA, GSAx, high-danger, zone-entry, and deployment claims remain blocked".to_string(),
    }
}

/// Shared data-path: resolves query params, applies filters,
/// sorts, returns rows + total. Both the HTML and JSON
/// handlers call this so they can't drift.
struct LeaderResult {
    rows: Vec<LeaderRow>,
    total: usize,
    sort_key: SortKey,
    pos_active_upper: String,
    top_n: usize,
    rank_offset: usize,
    raw_filters: Vec<String>,
    active_label: String,
    active_season_id: Season,
    active_season: String,
    active_season_type: SeasonType,
}

fn leaders_view_from_template_rows(
    rows: &[LeaderRow],
    sort_key: SortKey,
    season: Season,
    season_type: SeasonType,
) -> LeadersView {
    let mut view = LeadersView::new(
        leaders_view_context(season, season_type),
        LeaderKind::Skaters,
    );
    view.sort = Some(SortState {
        key: VmSortKey::from(sort_key.url_token()),
        label: sort_key.label().to_owned(),
        direction: SortDirection::Desc,
    });
    view.rows = rows
        .iter()
        .enumerate()
        .map(|(idx, row)| icelines_core::LeaderRow {
            rank: idx as u32 + 1,
            player_id: PlayerId(row.nhl_id),
            display_name: row.name.clone(),
            team: TeamAbbr(row.team.clone()),
            position: position_from_template_row(row.position.as_str()),
            primary: leader_primary_metric(row, sort_key),
            secondary: {
                let mut cells = vec![
                    web_metric_int("gp", "GP", row.gp as i64, MetricUnit::Games),
                    web_metric_int("goals", "G", row.goals as i64, MetricUnit::Goals),
                    web_metric_int("assists", "A", row.assists as i64, MetricUnit::Assists),
                    web_metric_int("points", "P", row.points as i64, MetricUnit::Points),
                ];
                if let Some(n) = row.ev_goals {
                    cells.push(web_metric_int(
                        "ev_goals",
                        "EV G",
                        n as i64,
                        MetricUnit::Goals,
                    ));
                }
                if let Some(n) = row.ev_assists {
                    cells.push(web_metric_int(
                        "ev_assists",
                        "EV A",
                        n as i64,
                        MetricUnit::Assists,
                    ));
                }
                cells
            },
            catalog_metrics: Vec::new(),
            tokens: vec![SemanticToken::SupportingEvidence],
        })
        .collect();
    if view.rows.is_empty() {
        view.empty_state = Some(EmptyState {
            kind: EmptyKind::NoRows,
            title: "No leaders".to_owned(),
            detail: Some("No leaders matched the selected filters.".to_owned()),
            recovery: Vec::new(),
        });
    }
    view
}

fn leaders_view_context(season: Season, season_type: SeasonType) -> ViewContext {
    let mut context = ViewContext::new(ViewWindow::new(season, season_type));
    context
        .source_state
        .push(SourceState::complete(SourceKind::Roster));
    context
}

fn apply_leaders_warning_state(view: &mut LeadersView, pos: &str) {
    if pos != "G" {
        return;
    }

    let recovery = vec![RecoveryAction {
        label: "Open goalie leaders".to_owned(),
        action: RecoveryActionKind::OpenRoute {
            route: "goalies".to_owned(),
        },
    }];
    view.warnings.push(ViewWarning {
        kind: WarningKind::UnsupportedFilter,
        source: None,
        message: "The leaders surface is skater-only; use goalies for goalie leaders.".to_owned(),
        recovery: recovery.clone(),
    });
    if view.rows.is_empty() {
        view.empty_state = Some(EmptyState {
            kind: EmptyKind::NoRows,
            title: "No skater leaders".to_owned(),
            detail: Some(
                "The leaders surface is skater-only; use the goalies surface for goalie leaders."
                    .to_owned(),
            ),
            recovery,
        });
    }
}

fn position_from_template_row(position: &str) -> Position {
    match position {
        "C" => Position::Center,
        "LW" => Position::LeftWing,
        "RW" => Position::RightWing,
        "D" => Position::Defense,
        "G" => Position::Goalie,
        _ => Position::Defense,
    }
}

fn web_metric_int(key: &str, label: &str, value: i64, unit: MetricUnit) -> MetricCell {
    MetricCell {
        key: StatKey::from(key),
        label: label.to_owned(),
        value: MetricValue::Integer(value),
        unit,
        precision: ValuePrecision::Integer,
        token: None,
    }
}

fn web_metric_text(key: &str, label: &str, value: String) -> MetricCell {
    MetricCell {
        key: StatKey::from(key),
        label: label.to_owned(),
        value: MetricValue::Text(value),
        unit: MetricUnit::None,
        precision: ValuePrecision::Raw,
        token: Some(SemanticToken::DecisionHighlight),
    }
}

fn leader_primary_metric(row: &LeaderRow, sort_key: SortKey) -> MetricCell {
    match sort_key {
        SortKey::Points => {
            web_metric_int("points", "Points", row.points as i64, MetricUnit::Points)
        }
        SortKey::Goals => web_metric_int("goals", "Goals", row.goals as i64, MetricUnit::Goals),
        SortKey::Assists => web_metric_int(
            "assists",
            "Assists",
            row.assists as i64,
            MetricUnit::Assists,
        ),
        SortKey::Games => web_metric_int("gp", "Games", row.gp as i64, MetricUnit::Games),
        SortKey::PointsPerGame => {
            web_metric_text("points_per_game", "Points/Game", row.ppg_str.clone())
        }
        SortKey::PlusMinus => web_metric_text("plus_minus", "+/-", row.plus_minus_str.clone()),
        SortKey::Pim => web_metric_int("pim", "PIM", row.pim as i64, MetricUnit::Count),
        SortKey::Shots => web_metric_int("shots", "Shots", row.shots as i64, MetricUnit::Count),
        SortKey::ShootingPct => {
            web_metric_text("shooting_pct", "SH%", row.shooting_pct_str.clone())
        }
        SortKey::Hits => web_metric_text("hits", "Hits", row.hits_str.clone()),
        SortKey::Blocks => web_metric_text("blocks", "Blocks", row.blocks_str.clone()),
        SortKey::FaceoffPct => web_metric_text("faceoff_pct", "FOW%", row.faceoff_pct_str.clone()),
        SortKey::PowerPlayPoints => web_metric_int(
            "pp_points",
            "PP P",
            row.pp_points as i64,
            MetricUnit::Points,
        ),
        SortKey::PointsPer60 => {
            web_metric_text("points_per_60", "P/60", row.points_per_60_str.clone())
        }
        SortKey::GoalsPer60 => {
            web_metric_text("goals_per_60", "G/60", row.goals_per_60_str.clone())
        }
        SortKey::AssistsPer60 => {
            web_metric_text("assists_per_60", "A/60", row.assists_per_60_str.clone())
        }
        SortKey::HitsPer60 => {
            web_metric_text("hits_per_60", "Hits/60", row.hits_per_60_str.clone())
        }
        SortKey::BlocksPer60 => {
            web_metric_text("blocks_per_60", "Blocks/60", row.blocks_per_60_str.clone())
        }
        SortKey::Breakout | SortKey::Decline => web_metric_text(
            "points_delta",
            sort_key.label(),
            row.points_delta_str.clone(),
        ),
    }
}

fn leader_secondary_i64(row: &icelines_core::LeaderRow, key: &str) -> Option<i64> {
    row.secondary
        .iter()
        .find(|metric| metric.key.0 == key)
        .and_then(|metric| match metric.value {
            MetricValue::Integer(value) => Some(value),
            _ => None,
        })
}

fn leader_json_rows_from_view(view: &LeadersView) -> Vec<LeaderJsonRow> {
    view.rows
        .iter()
        .map(|row| {
            let games = leader_secondary_i64(row, "gp").unwrap_or_default() as u32;
            let points = leader_secondary_i64(row, "points").unwrap_or_default() as u32;
            LeaderJsonRow {
                nhl_id: row.player_id.0,
                name: row.display_name.clone(),
                position: row.position.abbreviation().to_owned(),
                team: row.team.0.clone(),
                team_abbrev: row.team.0.clone(),
                games,
                goals: leader_secondary_i64(row, "goals").unwrap_or_default() as u32,
                assists: leader_secondary_i64(row, "assists").unwrap_or_default() as u32,
                ev_goals: leader_secondary_i64(row, "ev_goals").map(|n| n as u32),
                ev_assists: leader_secondary_i64(row, "ev_assists").map(|n| n as u32),
                points,
                points_per_game: if games > 0 {
                    Some(points as f64 / games as f64)
                } else {
                    None
                },
            }
        })
        .collect()
}

fn leaders_source_state_labels(view: &LeadersView) -> (&'static str, &'static str) {
    view.context
        .source_state
        .first()
        .map(|state| {
            (
                source_kind_label(state.source),
                completeness_label(state.state),
            )
        })
        .unwrap_or(("unknown", "unavailable"))
}

fn source_kind_label(source: SourceKind) -> &'static str {
    match source {
        SourceKind::Roster => "roster",
        SourceKind::Schedule => "schedule",
        SourceKind::Scores => "scores",
        SourceKind::Playoffs => "playoffs",
        SourceKind::Favorites => "favorites",
        SourceKind::Watchlist => "watchlist",
        SourceKind::Career => "career",
        SourceKind::Home => "home",
        SourceKind::Docs => "docs",
        SourceKind::GameLog => "game-log",
        SourceKind::Boxscore => "boxscore",
        SourceKind::PlayByPlay => "play-by-play",
        SourceKind::Shifts => "shifts",
        SourceKind::Transactions => "transactions",
        SourceKind::Contracts => "contracts",
        SourceKind::Standings => "standings",
        SourceKind::FantasyImport => "fantasy-import",
        SourceKind::Snapshot => "snapshot",
        SourceKind::Bundle => "bundle",
        SourceKind::Cache => "cache",
        SourceKind::Unknown => "unknown",
    }
}

fn completeness_label(completeness: Completeness) -> &'static str {
    match completeness {
        Completeness::Complete => "complete",
        Completeness::Partial => "partial",
        Completeness::Stale => "stale",
        Completeness::Unavailable => "unavailable",
    }
}

fn empty_kind_label(kind: EmptyKind) -> &'static str {
    match kind {
        EmptyKind::NoRows => "no_rows",
        EmptyKind::NoMatch => "no_match",
        EmptyKind::MissingSource => "missing_source",
        EmptyKind::UnsupportedWindow => "unsupported_window",
        EmptyKind::BadFilter => "bad_filter",
        EmptyKind::NotFound => "not_found",
    }
}

fn warning_kind_label(kind: WarningKind) -> &'static str {
    match kind {
        WarningKind::PartialSource => "partial_source",
        WarningKind::StaleSource => "stale_source",
        WarningKind::MissingSource => "missing_source",
        WarningKind::EstimatedDeployment => "estimated_deployment",
        WarningKind::DuplicateName => "duplicate_name",
        WarningKind::UnsupportedFilter => "unsupported_filter",
        WarningKind::RendererProjection => "renderer_projection",
    }
}

fn leader_template_rows_from_view(view: &LeadersView, rows: Vec<LeaderRow>) -> Vec<LeaderRow> {
    rows.into_iter()
        .zip(view.rows.iter())
        .map(|(mut row, view_row)| {
            row.nhl_id = view_row.player_id.0;
            row.name = view_row.display_name.clone();
            row.position = view_row.position.abbreviation().to_owned();
            row.team = view_row.team.0.clone();
            row.gp = leader_secondary_i64(view_row, "gp").unwrap_or_default() as u32;
            row.goals = leader_secondary_i64(view_row, "goals").unwrap_or_default() as u32;
            row.assists = leader_secondary_i64(view_row, "assists").unwrap_or_default() as u32;
            row.points = leader_secondary_i64(view_row, "points").unwrap_or_default() as u32;
            row.ppg_str = if row.gp > 0 {
                format!("{:.2}", row.points as f64 / row.gp as f64)
            } else {
                String::new()
            };
            row
        })
        .collect()
}

fn render_leaders_pts82_svg(rows: &[LeaderRow]) -> Option<String> {
    let bars: Vec<(&LeaderRow, f64)> = rows
        .iter()
        .filter_map(|row| {
            if row.gp == 0 {
                return None;
            }
            let value = row.points as f64 * 82.0 / row.gp as f64;
            if value.is_finite() && value > 0.0 {
                Some((row, value))
            } else {
                None
            }
        })
        .take(10)
        .collect();
    if bars.is_empty() {
        return None;
    }

    let max_value = bars.iter().map(|(_, value)| *value).fold(0.0_f64, f64::max);
    if !max_value.is_finite() || max_value <= 0.0 {
        return None;
    }

    let row_height = 28.0;
    let top_pad = 48.0;
    let bottom_pad = 28.0;
    let height = top_pad + row_height * bars.len() as f64 + bottom_pad;
    let chart_x = 190.0;
    let chart_width = 460.0;
    let label_x = 16.0;
    let value_x = chart_x + chart_width + 14.0;
    let mut svg = format!(
        r##"<svg class="leaders-pts82-svg" role="img" aria-labelledby="leaders-svg-title leaders-svg-desc" viewBox="0 0 760 {:.0}" xmlns="http://www.w3.org/2000/svg">
<title id="leaders-svg-title">Pts/82 leaders</title>
<desc id="leaders-svg-desc">Current-window points per 82 games for the top returned skaters.</desc>
<rect width="760" height="{:.0}" rx="8" fill="#f8fafc"/>
<text x="16" y="28" font-family="system-ui, -apple-system, Segoe UI, sans-serif" font-size="18" font-weight="700" fill="#172033">Pts/82 leaders</text>
"##,
        height, height
    );

    for (idx, (row, value)) in bars.iter().enumerate() {
        let y = top_pad + idx as f64 * row_height;
        let width = ((*value / max_value) * chart_width).max(2.0);
        let name = escape_svg_text(&row.name);
        let team = escape_svg_text(&row.team);
        let position = escape_svg_text(&row.position);
        svg.push_str(&format!(
            r##"<text x="{label_x}" y="{:.1}" font-family="system-ui, -apple-system, Segoe UI, sans-serif" font-size="12" fill="#334155">{}. {name}</text>
<rect x="{chart_x}" y="{:.1}" width="{:.1}" height="16" rx="4" fill="#2563eb"/>
<text x="{value_x}" y="{:.1}" font-family="system-ui, -apple-system, Segoe UI, sans-serif" font-size="12" font-weight="700" fill="#172033">{:.1}</text>
<text x="708" y="{:.1}" font-family="system-ui, -apple-system, Segoe UI, sans-serif" font-size="11" text-anchor="end" fill="#64748b">{team} {position}</text>
"##,
            y + 14.0,
            idx + 1,
            y,
            width,
            y + 13.0,
            value,
            y + 13.0
        ));
    }

    svg.push_str("</svg>");
    Some(svg)
}

fn escape_svg_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn recovery_href(action: &RecoveryActionKind) -> Option<String> {
    match action {
        RecoveryActionKind::OpenRoute { route } => {
            Some(format!("/{}", route.trim_start_matches('/')))
        }
        RecoveryActionKind::ClearFilter { .. } => Some("/leaders".to_owned()),
        RecoveryActionKind::ChangeWindow { .. }
        | RecoveryActionKind::InstallData { .. }
        | RecoveryActionKind::RefreshSource { .. } => None,
    }
}

fn recovery_links(actions: &[RecoveryAction]) -> Vec<RecoveryLink> {
    actions
        .iter()
        .filter_map(|action| {
            recovery_href(&action.action).map(|href| RecoveryLink {
                label: action.label.clone(),
                href,
            })
        })
        .collect()
}

fn template_warnings(warnings: &[ViewWarning]) -> Vec<TemplateWarning> {
    warnings
        .iter()
        .map(|warning| TemplateWarning {
            kind: warning_kind_label(warning.kind).to_owned(),
            message: warning.message.clone(),
            recovery: recovery_links(&warning.recovery),
        })
        .collect()
}

async fn build_leader_result(
    state: &WebState,
    q: &LeadersQuery,
    raw_query: &str,
) -> Result<LeaderResult, Response> {
    let (season_str, season_type, active_label) = {
        let cfg = state.config.read().await;
        (
            cfg.active_season.clone(),
            SeasonType::parse_lossy(&cfg.active_season_type),
            cfg.active_label.clone(),
        )
    };
    let season_u32: u32 = season_str.parse().map_err(|e| {
        leaders_json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            q,
            season_str.clone(),
            season_type,
            icelines_query_contract::url_input::parse_filters_from_query(raw_query),
            format!("active season '{season_str}' is not a valid YYYYZZZZ id: {e}"),
        )
    })?;
    let season = Season(season_u32);

    let raw_filters = icelines_query_contract::url_input::parse_filters_from_query(raw_query);

    // Wave 19 — partition new-grammar filters from legacy
    // residue, mirroring the /leaders HTML route fix.
    let (new_plans, legacy_residue, helpful_errs) = partition_new_pipeline_filters(&raw_filters);
    if !helpful_errs.is_empty() {
        return Err(leaders_json_error(
            StatusCode::BAD_REQUEST,
            q,
            season_str,
            season_type,
            raw_filters,
            helpful_errs.join("\n"),
        ));
    }

    if let Err(e) = icelines_query::combine_filter_exprs(&legacy_residue) {
        let hint = e
            .hint()
            .unwrap_or("see `icelines docs` for the filter grammar");
        return Err(leaders_json_error(
            StatusCode::BAD_REQUEST,
            q,
            season_str.clone(),
            season_type,
            raw_filters.clone(),
            format!("{e}. Hint: {hint}"),
        ));
    }

    let filter_expr = icelines_query::combine_filter_exprs(&legacy_residue).map_err(|e| {
        let hint = e
            .hint()
            .unwrap_or("see `icelines docs` for the filter grammar");
        (
            StatusCode::BAD_REQUEST,
            Html(format!(
                "<!doctype html><html><body>\
                         <h1>Bad filter</h1><p>{e}</p>\
                         <p style=\"color:#b71c1c\"><strong>Hint:</strong> {hint}</p>\
                         <p><a href=\"/leaders\">← back to leaders</a></p>\
                         </body></html>",
            )),
        )
            .into_response()
    })?;

    let sort_key = SortKey::from_query(q.sort.as_deref());
    let pos_filter = q.pos.as_deref().and_then(parse_position_filter);
    let (rank_start, rank_end) = rank_window(q)?;
    let top_n = rank_end - rank_start + 1;
    let pos_active_upper = q
        .pos
        .as_deref()
        .map(str::to_ascii_uppercase)
        .unwrap_or_default();
    let bio = super::BioConstraints {
        age_min: q.age_min,
        age_max: q.age_max,
        birth_year_min: q.birth_year_min,
        birth_year_max: q.birth_year_max,
        draft_min: q.draft_year_min,
        draft_max: q.draft_year_max,
        height_min: q.height_min,
        height_max: q.height_max,
        weight_min: q.weight_min,
        weight_max: q.weight_max,
        country: q
            .country
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty()),
        shoots: q
            .shoots
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty()),
    };

    let roster_capture = roster_for_query(state, q)?;
    let (rows, total) = {
        let repo = state.repo.read().await;

        // Sasq.4 — build a pid→prior_points map by reading
        // the prior season same-type once. The lazy career
        // fan-out (UX.1) ensures historical seasons are
        // loaded into the repo when player cards have been
        // visited; otherwise this map is empty and breakout
        // sort silently degrades to 0-everywhere.
        let prior_season = icelines_core::model::Season(
            season.0.saturating_sub(10001), // YYYYZZZZ → (Y-1)(Z-1)
        );
        let prior_points: std::collections::HashMap<u32, u32> = repo
            .skaters(prior_season, season_type)
            .map(|v| (v.id().0, q.points_mode.points(&v)))
            .collect();

        // Wave 22 — hoist provider/clock construction out of
        // the per-player .filter() closure. Was rebuilt N
        // times (one per skater), each doing redundant Path
        // resolution + DataStore::open work.
        let new_plans_provider = if new_plans.is_empty() {
            None
        } else {
            Some(icelines_fetch::query_provider::IcelinesProvider::new(
                std::env::var_os("HOME")
                    .or_else(|| std::env::var_os("USERPROFILE"))
                    .map(std::path::PathBuf::from)
                    .unwrap_or_default()
                    .join(".icelines")
                    .join("data"),
            ))
        };
        let new_plans_clock = icelines_core::freshness::SystemClock;

        let mut all: Vec<LeaderRow> = repo
            .skaters(season, season_type)
            .filter(|v| {
                let member = roster_capture
                    .as_ref()
                    .is_some_and(|r| r.player_ids.contains(&v.id().0));
                match q.roster.as_deref().unwrap_or("all") {
                    "current" => member,
                    "former" => !member,
                    _ => true,
                }
            })
            .filter(|v| {
                q.team.as_deref().is_none_or(|team| {
                    team.is_empty()
                        || v.team_display()
                            .split('/')
                            .any(|t| t.eq_ignore_ascii_case(team))
                })
            })
            .filter(|v| match pos_filter {
                None => true,
                Some(PosFilter::Exact(p)) => v.position() == p,
                Some(PosFilter::Forwards) => matches!(
                    v.position(),
                    Position::Center | Position::LeftWing | Position::RightWing
                ),
            })
            .filter(|v| match &filter_expr {
                None => true,
                Some(expr) => expr.matches(v),
            })
            .filter(|v| {
                // Wave 19 — apply new-pipeline plans
                // (Phase Art Ross grammar — `<`, `IN`,
                // `BETWEEN`, `LIKE`, sliding/career/league).
                if new_plans.is_empty() {
                    return true;
                }
                let ctx = icelines_query::EvalCtx::from_clock(
                    new_plans_provider.as_ref().unwrap(),
                    icelines_query::StrictMode::Off,
                    false,
                    &new_plans_clock,
                    season.0,
                );
                new_plans.iter().all(|plan| plan.root.matches(v, &ctx))
            })
            .filter(|v| bio.matches(v, season.0))
            .map(|v| {
                let prev = prior_points.get(&v.id().0).copied();
                super::shared::project_leader_row_with_points_mode(&v, prev, q.points_mode)
            })
            .collect();
        let total = all.len();

        all.sort_by(|a, b| {
            if let Some(order) = count_leader_order(sort_key, a, b) {
                return order;
            }
            let primary = match sort_key {
                SortKey::Points => b.points.cmp(&a.points),
                SortKey::Goals => b.goals.cmp(&a.goals),
                SortKey::Assists => b.assists.cmp(&a.assists),
                SortKey::Games => b.gp.cmp(&a.gp),
                SortKey::PointsPerGame => {
                    let ap = if a.gp > 0 {
                        a.points as f64 / a.gp as f64
                    } else {
                        0.0
                    };
                    let bp = if b.gp > 0 {
                        b.points as f64 / b.gp as f64
                    } else {
                        0.0
                    };
                    bp.partial_cmp(&ap).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::PlusMinus => b.plus_minus.cmp(&a.plus_minus),
                SortKey::Pim => b.pim.cmp(&a.pim),
                SortKey::Shots => b.shots.cmp(&a.shots),
                SortKey::ShootingPct => {
                    let av = a.shooting_pct.unwrap_or(f32::NEG_INFINITY);
                    let bv = b.shooting_pct.unwrap_or(f32::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::Hits => b.hits.unwrap_or(0).cmp(&a.hits.unwrap_or(0)),
                SortKey::Blocks => b.blocks.unwrap_or(0).cmp(&a.blocks.unwrap_or(0)),
                SortKey::FaceoffPct => {
                    let av = a.faceoff_pct.unwrap_or(f32::NEG_INFINITY);
                    let bv = b.faceoff_pct.unwrap_or(f32::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::PowerPlayPoints => b.pp_points.cmp(&a.pp_points),
                SortKey::PointsPer60 => {
                    let av = a.points_per_60.unwrap_or(f64::NEG_INFINITY);
                    let bv = b.points_per_60.unwrap_or(f64::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::GoalsPer60 => {
                    let av = a.goals_per_60.unwrap_or(f64::NEG_INFINITY);
                    let bv = b.goals_per_60.unwrap_or(f64::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::AssistsPer60 => {
                    let av = a.assists_per_60.unwrap_or(f64::NEG_INFINITY);
                    let bv = b.assists_per_60.unwrap_or(f64::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::HitsPer60 => {
                    let av = a.hits_per_60.unwrap_or(f64::NEG_INFINITY);
                    let bv = b.hits_per_60.unwrap_or(f64::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::BlocksPer60 => {
                    let av = a.blocks_per_60.unwrap_or(f64::NEG_INFINITY);
                    let bv = b.blocks_per_60.unwrap_or(f64::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::Breakout => {
                    let av = a.points_delta.unwrap_or(i32::MIN);
                    let bv = b.points_delta.unwrap_or(i32::MIN);
                    bv.cmp(&av)
                }
                SortKey::Decline => {
                    let av = a.points_delta.unwrap_or(i32::MAX);
                    let bv = b.points_delta.unwrap_or(i32::MAX);
                    av.cmp(&bv)
                }
            };
            primary
                .then(b.points.cmp(&a.points))
                .then(a.name.cmp(&b.name))
        });
        if q.order.is_some() || q.then_by.is_some() {
            let chain = crate::query_report::regular_chain(
                q.sort.as_deref().unwrap_or("points"),
                q.order.as_deref().unwrap_or("desc"),
                q.then_by.as_deref().unwrap_or(""),
            )
            .map_err(|e| (StatusCode::BAD_REQUEST, e).into_response())?;
            crate::query_report::sort_regular(&mut all, &chain);
        }
        all.drain(..(rank_start - 1).min(all.len()));
        all.truncate(top_n);
        (all, total)
    };

    Ok(LeaderResult {
        rows,
        total,
        sort_key,
        pos_active_upper,
        top_n,
        rank_offset: rank_start - 1,
        raw_filters,
        active_label,
        active_season_id: season,
        active_season: season_str,
        active_season_type: season_type,
    })
}

/// `GET /api/v1/leaders` — JSON twin of `/leaders`.
fn roster_for_query(
    state: &WebState,
    q: &LeadersQuery,
) -> Result<Option<icelines_fetch::date_range::CurrentRosterCapture>, Response> {
    let scope = q.roster.as_deref().unwrap_or("all");
    if scope == "all" {
        return Ok(None);
    }
    if !matches!(scope, "current" | "former") {
        return Err((
            StatusCode::BAD_REQUEST,
            "roster must be all, current or former",
        )
            .into_response());
    }
    let team = q.team.as_deref().filter(|s| !s.is_empty()).ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            "Select a franchise before filtering roster membership",
        )
            .into_response()
    })?;
    let root = state.snapshots_root.as_ref().as_deref().ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            "Current-roster evidence is unavailable",
        )
            .into_response()
    })?;
    icelines_fetch::date_range::load_current_roster(root, &team.to_ascii_uppercase())
        .map(Some)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()).into_response())
}
pub async fn get_leaders_json(
    State(state): State<WebState>,
    Query(q): Query<LeadersQuery>,
    uri: axum::http::Uri,
) -> Response {
    let raw_query = uri.query().unwrap_or("");
    if q.date_from.is_some() || q.date_to.is_some() {
        if q.points_mode != icelines_query_contract::points::PointsMode::All
            || q.rank_from.is_some()
            || q.rank_to.is_some()
        {
            return (StatusCode::BAD_REQUEST,"Season points modes and rank ranges require season totals; clear them before applying date bounds.").into_response();
        }
        if q.age_min.is_some()
            || q.age_max.is_some()
            || q.birth_year_min.is_some()
            || q.birth_year_max.is_some()
            || q.draft_year_min.is_some()
            || q.draft_year_max.is_some()
            || q.height_min.is_some()
            || q.height_max.is_some()
            || q.weight_min.is_some()
            || q.weight_max.is_some()
            || q.country.as_deref().is_some_and(|s| !s.is_empty())
            || q.shoots.as_deref().is_some_and(|s| !s.is_empty())
        {
            return (StatusCode::BAD_REQUEST,"Demographic filters require season evidence; clear them before applying date bounds.").into_response();
        }

        return super::date_range::export_from_uri(state, uri).await;
    }
    if q.format.as_deref() == Some("csv") {
        return match build_leaders_template(&state, q, raw_query).await {
            Ok(t) => {
                let csv = t.report().csv();
                (
                    [(axum::http::header::CONTENT_TYPE, "text/csv; charset=utf-8")],
                    csv,
                )
                    .into_response()
            }
            Err(e) => e,
        };
    }
    let result = match build_leader_result(&state, &q, raw_query).await {
        Ok(r) => r,
        Err(resp) => return resp,
    };

    let mut leaders_view = leaders_view_from_template_rows(
        &result.rows,
        result.sort_key,
        result.active_season_id,
        result.active_season_type,
    );
    for row in &mut leaders_view.rows {
        row.rank += result.rank_offset as u32;
    }
    apply_leaders_warning_state(&mut leaders_view, &result.pos_active_upper);
    let returned = leaders_view.rows.len();
    let data = leader_json_rows_from_view(&leaders_view);

    let meta = LeadersMeta {
        points_mode: q.points_mode,
        season: result.active_season,
        season_type: result.active_season_type.label().to_owned(),
        sort: result.sort_key.url_token().to_owned(),
        position_filter: if result.pos_active_upper.is_empty() {
            None
        } else {
            Some(result.pos_active_upper)
        },
        active_filters: result.raw_filters,
        completeness: leaders_view.context.completeness,
        source_state: leaders_view.context.source_state.clone(),
        total: result.total,
        returned,
        top: result.top_n,
        empty_state: leaders_view.empty_state.clone(),
        warnings: leaders_view.warnings.clone(),
        moneypuck_source: moneypuck_source_authority(),
    };

    // Suppress unused warning on active_label — the JSON
    // surface doesn't render it (the meta has season +
    // season_type which clients can format themselves).
    let _ = result.active_label;
    let _ = uri;

    let mut meta = serde_json::to_value(meta).unwrap_or_default();
    meta["sort"] = serde_json::json!(q.sort.as_deref().unwrap_or("points"));
    meta["order"] = serde_json::json!(q.order.as_deref().unwrap_or("desc"));
    meta["sort_chain"] = serde_json::json!(crate::query_report::regular_chain(
        q.sort.as_deref().unwrap_or("points"),
        q.order.as_deref().unwrap_or("desc"),
        q.then_by.as_deref().unwrap_or("")
    )
    .unwrap_or_default());
    meta["roster_scope"] = serde_json::json!(q.roster.as_deref().unwrap_or("all"));
    meta["current_roster"]=serde_json::json!(roster_for_query(&state,&q).ok().flatten().map(|r|serde_json::json!({"fetched_at":r.fetched_at,"url":r.source.url,"sha256":r.source.sha256})));
    meta["bio_display"] = serde_json::to_value(
        crate::query_bio::BioDisplay::load(
            &state,
            q.bio_column,
            result.active_season_id.0,
            q.team.as_deref().unwrap_or(""),
            result.rows.iter().map(|r| r.nhl_id),
        )
        .await,
    )
    .unwrap_or_default();
    meta["franchise"] = serde_json::json!(q.team);
    crate::api::json_data_meta("leaders", data, meta)
}

pub async fn get_leaders(
    State(state): State<WebState>,
    Query(q): Query<LeadersQuery>,
    uri: axum::http::Uri,
) -> Response {
    if q.date_from.is_some() || q.date_to.is_some() {
        if q.points_mode != icelines_query_contract::points::PointsMode::All
            || q.rank_from.is_some()
            || q.rank_to.is_some()
        {
            return (StatusCode::BAD_REQUEST,"Season points modes and rank ranges require season totals; clear them before applying date bounds.").into_response();
        }
        if q.age_min.is_some()
            || q.age_max.is_some()
            || q.birth_year_min.is_some()
            || q.birth_year_max.is_some()
            || q.draft_year_min.is_some()
            || q.draft_year_max.is_some()
            || q.height_min.is_some()
            || q.height_max.is_some()
            || q.weight_min.is_some()
            || q.weight_max.is_some()
            || q.country.as_deref().is_some_and(|s| !s.is_empty())
            || q.shoots.as_deref().is_some_and(|s| !s.is_empty())
        {
            return (StatusCode::BAD_REQUEST,"Demographic filters require season evidence; clear them before applying date bounds.").into_response();
        }

        return super::date_range::html_from_uri(state, uri).await;
    }
    match build_leaders_template(&state, q, uri.query().unwrap_or("")).await {
        Ok(tmpl) => match tmpl.render() {
            Ok(html) => Html(html).into_response(),
            Err(e) => error_page(format!("template render failed: {e}")),
        },
        Err(response) => response,
    }
}

pub async fn build_leaders_template(
    state: &WebState,
    q: LeadersQuery,
    raw_query: &str,
) -> Result<LeadersTemplate, Response> {
    // Extract repeated `?filter=` from the raw query string.
    // The default `Query<HashMap>` collapses repeats; the
    // typed `Query<LeadersQuery>` above only captures
    // sort/pos/top because Option<String> overwrites on
    // re-parse. For filter, we need ALL occurrences ANDed.
    let raw_filters = icelines_query_contract::url_input::parse_filters_from_query(raw_query);

    // QueryA — pre-extract bio atoms from each filter's
    // top-level AND chain via the shared icelines-query crate.
    // Stat residue (stat-only pieces) is recombined for the
    // catalog parser. Filters containing OR/NOT bypass the
    // splitter and pass whole-cloth to the stat parser; users
    // who need OR with bio terms can fall back to the discrete
    // Bio Filters accordion.
    let (extracted_bio, stat_filters) = super::extract_bio(&raw_filters);

    // Wave 17 — partition stat filters into new-pipeline
    // plans (handle the full Phase Art Ross grammar:
    // `<` `>` `!=` `IN` `BETWEEN` `LIKE` + sliding/career/
    // league atoms) vs legacy-residue (the leftover that
    // the legacy parser still handles). Helpful errors
    // surface as 400 BadFilter directly.
    let (new_plans, legacy_residue, helpful_errs) = partition_new_pipeline_filters(&stat_filters);
    if !helpful_errs.is_empty() {
        let body = format!(
            "<!doctype html><html><body>\
                     <h1>Bad filter</h1><pre>{}</pre>\
                     <p><a href=\"/leaders\">← back to leaders</a></p>\
                     </body></html>",
            helpful_errs
                .join("\n")
                .replace('<', "&lt;")
                .replace('>', "&gt;"),
        );
        return Err((StatusCode::BAD_REQUEST, Html(body)).into_response());
    }

    let filter_expr_result = icelines_query::combine_filter_exprs(&legacy_residue);
    // Resolve active (season, season_type) from config.
    let (season_str, season_type, active_label) = {
        let cfg = state.config.read().await;
        (
            cfg.active_season.clone(),
            SeasonType::parse_lossy(&cfg.active_season_type),
            cfg.active_label.clone(),
        )
    };
    let season_u32: u32 = match season_str.parse() {
        Ok(n) => n,
        Err(e) => {
            return Err(error_page(format!(
                "active season '{season_str}' is not a valid YYYYZZZZ id: {e}"
            )));
        }
    };
    let season = Season(season_u32);

    // Resolve query params into typed values. Invalid
    // `?pos=` is treated as no filter (per spec: don't error
    // for things the user might be exploring); invalid sort
    // falls through to the default (Points).
    let sort_key = SortKey::from_query(q.sort.as_deref());
    let pos_filter = q.pos.as_deref().and_then(parse_position_filter);
    let (rank_start, rank_end) = rank_window(&q)?;
    let top_n = rank_end - rank_start + 1;

    // If filter parsing failed, render a 400 page with the
    // hint surfaced from the parser. (Per spec: BadFilter is
    // a 400, not a 500 — the user typed something invalid;
    // it's not an internal bug.)
    let filter_expr = match filter_expr_result {
        Ok(opt) => opt,
        Err(e) => {
            let hint = e
                .hint()
                .unwrap_or("see `icelines docs` for the filter grammar");
            return Err((
                StatusCode::BAD_REQUEST,
                Html(format!(
                    "<!doctype html><html><body>\
                             <h1>Bad filter</h1>\
                             <p>{e}</p>\
                             <p style=\"color:#b71c1c\"><strong>Hint:</strong> {hint}</p>\
                             <p><a href=\"/leaders\">← back to leaders</a></p>\
                             </body></html>",
                )),
            )
                .into_response());
        }
    };

    // QueryA — discrete query params seed the BioConstraints,
    // grammar atoms then merge in (tightening min/max bounds,
    // overwriting country/shoots). Country/shoots are
    // uppercased and trimmed; empty strings are dropped.
    let mut bio = super::BioConstraints {
        age_min: q.age_min,
        age_max: q.age_max,
        birth_year_min: q.birth_year_min,
        birth_year_max: q.birth_year_max,
        draft_min: q.draft_year_min,
        draft_max: q.draft_year_max,
        height_min: q.height_min,
        height_max: q.height_max,
        weight_min: q.weight_min,
        weight_max: q.weight_max,
        country: q
            .country
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty()),
        shoots: q
            .shoots
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty()),
    };
    for atom in &extracted_bio {
        bio.merge(atom);
    }
    // Snapshot for templating — BioConstraints fields are
    // primitives so the form re-render below reads them back.
    let bio_age_min = bio.age_min;
    let bio_age_max = bio.age_max;
    let bio_birth_year_min = bio.birth_year_min;
    let bio_birth_year_max = bio.birth_year_max;
    let bio_draft_min = bio.draft_min;
    let bio_draft_max = bio.draft_max;
    let bio_height_min = bio.height_min;
    let bio_height_max = bio.height_max;
    let bio_weight_min = bio.weight_min;
    let bio_weight_max = bio.weight_max;
    let bio_country = bio.country.clone();
    let bio_shoots = bio.shoots.clone();

    // Brief read of the repo. Project each PlayerView into a
    // LeaderRow inside the lock scope (per spec: views must
    // not escape the lock; we copy out scalar fields).
    let roster_capture = roster_for_query(state, &q)?;
    let (rows, total) = {
        let repo = state.repo.read().await;

        // Wave 22 — hoist provider/clock construction out of
        // the per-player .filter() closure (same fix pattern
        // as build_leader_result).
        let new_plans_provider = if new_plans.is_empty() {
            None
        } else {
            Some(icelines_fetch::query_provider::IcelinesProvider::new(
                std::env::var_os("HOME")
                    .or_else(|| std::env::var_os("USERPROFILE"))
                    .map(std::path::PathBuf::from)
                    .unwrap_or_default()
                    .join(".icelines")
                    .join("data"),
            ))
        };
        let new_plans_clock = icelines_core::freshness::SystemClock;

        let mut all: Vec<LeaderRow> = repo
            .skaters(season, season_type)
            .filter(|v| {
                let member = roster_capture
                    .as_ref()
                    .is_some_and(|r| r.player_ids.contains(&v.id().0));
                match q.roster.as_deref().unwrap_or("all") {
                    "current" => member,
                    "former" => !member,
                    _ => true,
                }
            })
            .filter(|v| {
                q.team.as_deref().is_none_or(|team| {
                    team.is_empty()
                        || v.team_display()
                            .split('/')
                            .any(|t| t.eq_ignore_ascii_case(team))
                })
            })
            .filter(|v| match pos_filter {
                None => true,
                Some(PosFilter::Exact(p)) => v.position() == p,
                Some(PosFilter::Forwards) => matches!(
                    v.position(),
                    Position::Center | Position::LeftWing | Position::RightWing
                ),
            })
            .filter(|v| match &filter_expr {
                None => true,
                Some(expr) => expr.matches(v),
            })
            // Wave 17 — new-pipeline plans (every filter
            // shape from Phase Art Ross: `<`/`>`/`!=`/IN/
            // BETWEEN/LIKE plus sliding-window/career/league
            // atoms). Each plan must hold for the player
            // to be included. Provider falls back to
            // empty when boxscore/career data isn't local
            // (fail-closed default).
            .filter(|v| {
                if new_plans.is_empty() {
                    return true;
                }
                let ctx = icelines_query::EvalCtx::from_clock(
                    new_plans_provider.as_ref().unwrap(),
                    icelines_query::StrictMode::Off,
                    false,
                    &new_plans_clock,
                    season.0,
                );
                new_plans.iter().all(|plan| plan.root.matches(v, &ctx))
            })
            // QueryA — bio filters via shared icelines-query
            // BioConstraints. No-op when nothing is set; when
            // a constraint is set, players missing the bio
            // field (e.g. no birth_date for an age filter) are
            // excluded.
            .filter(|v| bio.matches(v, season.0))
            .map(|v| super::shared::project_leader_row_with_points_mode(&v, None, q.points_mode))
            .collect();
        let total = all.len();

        // Common count metrics use the shared ID tiebreak. Other web metrics
        // retain their existing secondary points/name ordering.
        all.sort_by(|a, b| {
            if let Some(order) = count_leader_order(sort_key, a, b) {
                return order;
            }
            let primary = match sort_key {
                SortKey::Points => b.points.cmp(&a.points),
                SortKey::Goals => b.goals.cmp(&a.goals),
                SortKey::Assists => b.assists.cmp(&a.assists),
                SortKey::Games => b.gp.cmp(&a.gp),
                SortKey::PointsPerGame => {
                    let a_ppg = if a.gp > 0 {
                        a.points as f64 / a.gp as f64
                    } else {
                        0.0
                    };
                    let b_ppg = if b.gp > 0 {
                        b.points as f64 / b.gp as f64
                    } else {
                        0.0
                    };
                    b_ppg
                        .partial_cmp(&a_ppg)
                        .unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::PlusMinus => b.plus_minus.cmp(&a.plus_minus),
                SortKey::Pim => b.pim.cmp(&a.pim),
                SortKey::Shots => b.shots.cmp(&a.shots),
                SortKey::ShootingPct => {
                    let av = a.shooting_pct.unwrap_or(f32::NEG_INFINITY);
                    let bv = b.shooting_pct.unwrap_or(f32::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::Hits => b.hits.unwrap_or(0).cmp(&a.hits.unwrap_or(0)),
                SortKey::Blocks => b.blocks.unwrap_or(0).cmp(&a.blocks.unwrap_or(0)),
                SortKey::FaceoffPct => {
                    let av = a.faceoff_pct.unwrap_or(f32::NEG_INFINITY);
                    let bv = b.faceoff_pct.unwrap_or(f32::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::PowerPlayPoints => b.pp_points.cmp(&a.pp_points),
                SortKey::PointsPer60 => {
                    let av = a.points_per_60.unwrap_or(f64::NEG_INFINITY);
                    let bv = b.points_per_60.unwrap_or(f64::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::GoalsPer60 => {
                    let av = a.goals_per_60.unwrap_or(f64::NEG_INFINITY);
                    let bv = b.goals_per_60.unwrap_or(f64::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::AssistsPer60 => {
                    let av = a.assists_per_60.unwrap_or(f64::NEG_INFINITY);
                    let bv = b.assists_per_60.unwrap_or(f64::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::HitsPer60 => {
                    let av = a.hits_per_60.unwrap_or(f64::NEG_INFINITY);
                    let bv = b.hits_per_60.unwrap_or(f64::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::BlocksPer60 => {
                    let av = a.blocks_per_60.unwrap_or(f64::NEG_INFINITY);
                    let bv = b.blocks_per_60.unwrap_or(f64::NEG_INFINITY);
                    bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
                }
                SortKey::Breakout => {
                    let av = a.points_delta.unwrap_or(i32::MIN);
                    let bv = b.points_delta.unwrap_or(i32::MIN);
                    bv.cmp(&av)
                }
                SortKey::Decline => {
                    let av = a.points_delta.unwrap_or(i32::MAX);
                    let bv = b.points_delta.unwrap_or(i32::MAX);
                    av.cmp(&bv)
                }
            };
            primary
                .then(b.points.cmp(&a.points))
                .then(a.name.cmp(&b.name))
        });
        if q.order.is_some() || q.then_by.is_some() {
            let chain = crate::query_report::regular_chain(
                q.sort.as_deref().unwrap_or("points"),
                q.order.as_deref().unwrap_or("desc"),
                q.then_by.as_deref().unwrap_or(""),
            )
            .map_err(|e| (StatusCode::BAD_REQUEST, e).into_response())?;
            crate::query_report::sort_regular(&mut all, &chain);
        }
        all.drain(..(rank_start - 1).min(all.len()));
        all.truncate(top_n);
        (all, total)
    };
    let mut leaders_view = leaders_view_from_template_rows(&rows, sort_key, season, season_type);
    let active_pos = q
        .pos
        .as_deref()
        .map(str::to_ascii_uppercase)
        .unwrap_or_default();
    apply_leaders_warning_state(&mut leaders_view, &active_pos);
    let rows = leader_template_rows_from_view(&leaders_view, rows);

    let active_sort_token = if matches!(q.sort.as_deref(), Some("name" | "position" | "team")) {
        q.sort.clone().unwrap()
    } else {
        sort_key.url_token().to_owned()
    };
    let (empty_title, empty_detail, empty_recovery) =
        leaders_view.empty_state.as_ref().map_or_else(
            || (String::new(), String::new(), Vec::new()),
            |empty| {
                (
                    empty.title.clone(),
                    empty.detail.clone().unwrap_or_default(),
                    recovery_links(&empty.recovery),
                )
            },
        );
    let empty_kind = leaders_view
        .empty_state
        .as_ref()
        .map(|empty| empty_kind_label(empty.kind).to_owned())
        .unwrap_or_else(|| "-".to_owned());
    let warning_count = leaders_view.warnings.len();
    let warning_kinds = if leaders_view.warnings.is_empty() {
        "-".to_owned()
    } else {
        leaders_view
            .warnings
            .iter()
            .map(|warning| warning_kind_label(warning.kind))
            .collect::<Vec<_>>()
            .join(";")
    };
    let warnings = template_warnings(&leaders_view.warnings);
    let (source_kind, source_completeness) = leaders_source_state_labels(&leaders_view);

    // Pre-compute the position chips + column headers so the
    // askama template doesn't need to compare String to &str.
    let pos_chips = leaders_position_chips(&active_pos);

    // UX.C — every SortKey variant lights up a header.
    // Display order matches `SortKey::ALL`. Adding a new
    // sort key automatically adds a column header.
    let col_headers = SortKey::ALL
        .iter()
        .map(|k| crate::templates::ColHeader {
            url_token: k.url_token().to_owned(),
            label: match k {
                SortKey::Games => "GP".to_owned(),
                SortKey::Goals => if q.points_mode == icelines_query_contract::points::PointsMode::EvenStrength {
                    "All G"
                } else {
                    "G"
                }
                .to_owned(),
                SortKey::Assists => if q.points_mode == icelines_query_contract::points::PointsMode::EvenStrength {
                    "All A"
                } else {
                    "A"
                }
                .to_owned(),
                SortKey::Points => if q.points_mode == icelines_query_contract::points::PointsMode::EvenStrength {
                    "EV P"
                } else {
                    "P"
                }
                .to_owned(),
                SortKey::PointsPerGame => {
                    if q.points_mode == icelines_query_contract::points::PointsMode::EvenStrength {
                        "EV P/GP"
                    } else {
                        "P/G"
                    }
                    .to_owned()
                }
                _ => k.label().to_owned(),
            },
            is_active: k.url_token() == active_sort_token.as_str(),
        })
        .collect();

    // Sasq.9 — bio filter values back into the template so
    // the form re-renders with the user's current selection.
    let opt_str = |o: Option<&dyn std::fmt::Display>| -> String {
        o.map(|v| v.to_string()).unwrap_or_default()
    };
    let bio_age_min_str = bio_age_min.as_ref().map(u32::to_string).unwrap_or_default();
    let bio_age_max_str = bio_age_max.as_ref().map(u32::to_string).unwrap_or_default();
    let bio_birth_year_min_str = bio_birth_year_min
        .map(|v| v.to_string())
        .unwrap_or_default();
    let bio_birth_year_max_str = bio_birth_year_max
        .map(|v| v.to_string())
        .unwrap_or_default();
    let bio_draft_min_str = bio_draft_min
        .as_ref()
        .map(u16::to_string)
        .unwrap_or_default();
    let bio_draft_max_str = bio_draft_max
        .as_ref()
        .map(u16::to_string)
        .unwrap_or_default();
    let bio_height_min_str = bio_height_min
        .as_ref()
        .map(u32::to_string)
        .unwrap_or_default();
    let bio_height_max_str = bio_height_max
        .as_ref()
        .map(u32::to_string)
        .unwrap_or_default();
    let bio_weight_min_str = bio_weight_min
        .as_ref()
        .map(u32::to_string)
        .unwrap_or_default();
    let bio_weight_max_str = bio_weight_max
        .as_ref()
        .map(u32::to_string)
        .unwrap_or_default();
    let bio_country_str = bio_country.clone().unwrap_or_default();
    let bio_shoots_str = bio_shoots.clone().unwrap_or_default();
    let bio_active = bio_age_min.is_some()
        || bio_age_max.is_some()
        || bio_birth_year_min.is_some()
        || bio_birth_year_max.is_some()
        || bio_draft_min.is_some()
        || bio_draft_max.is_some()
        || bio_height_min.is_some()
        || bio_height_max.is_some()
        || bio_weight_min.is_some()
        || bio_weight_max.is_some()
        || bio_country.is_some()
        || bio_shoots.is_some();
    let _ = opt_str;

    // Build &-prefixed URL suffix so chip/column-header links
    // preserve bio narrowing across nav. urlencoding-light:
    // values are numeric or short ASCII so we just push raw.
    let mut bio_query_suffix = format!("&points-mode={}", q.points_mode.token());
    bio_query_suffix.push_str(&format!("&rank-from={rank_start}&rank-to={rank_end}"));
    if let Some(v) = bio_age_min {
        bio_query_suffix.push_str(&format!("&age-min={v}"));
    }
    if let Some(v) = bio_age_max {
        bio_query_suffix.push_str(&format!("&age-max={v}"));
    }
    if let Some(v) = bio_birth_year_min {
        bio_query_suffix.push_str(&format!("&birth-year-min={v}"));
    }
    if let Some(v) = bio_birth_year_max {
        bio_query_suffix.push_str(&format!("&birth-year-max={v}"));
    }
    if let Some(v) = bio_draft_min {
        bio_query_suffix.push_str(&format!("&draft-min={v}"));
    }
    if let Some(v) = bio_draft_max {
        bio_query_suffix.push_str(&format!("&draft-max={v}"));
    }
    if let Some(v) = bio_height_min {
        bio_query_suffix.push_str(&format!("&height-min={v}"));
    }
    if let Some(v) = bio_height_max {
        bio_query_suffix.push_str(&format!("&height-max={v}"));
    }
    if let Some(v) = bio_weight_min {
        bio_query_suffix.push_str(&format!("&weight-min={v}"));
    }
    if let Some(v) = bio_weight_max {
        bio_query_suffix.push_str(&format!("&weight-max={v}"));
    }
    if let Some(v) = &bio_country {
        bio_query_suffix.push_str(&format!("&country={v}"));
    }
    if let Some(v) = &bio_shoots {
        bio_query_suffix.push_str(&format!("&shoots={v}"));
    }
    let result_active_filters = if raw_filters.is_empty() {
        "-".to_string()
    } else {
        raw_filters.join(";")
    };
    let mut context = Vec::new();
    let mut range = |label: &str, min: &str, max: &str| {
        let value = match (min.is_empty(), max.is_empty()) {
            (true, true) => return,
            (false, false) if min == max => format!("{label} = {min}"),
            (false, false) => format!("{label} {min}–{max}"),
            (false, true) => format!("{label} ≥ {min}"),
            (true, false) => format!("{label} ≤ {max}"),
        };
        context.push(value);
    };
    range("Age", &bio_age_min_str, &bio_age_max_str);
    range(
        "Birth year",
        &bio_birth_year_min_str,
        &bio_birth_year_max_str,
    );
    range("Draft year", &bio_draft_min_str, &bio_draft_max_str);
    range("Height (in)", &bio_height_min_str, &bio_height_max_str);
    range("Weight (lb)", &bio_weight_min_str, &bio_weight_max_str);
    if pos_filter.is_some() {
        context.push(format!("Position: {active_pos}"));
    }
    if !bio_country_str.is_empty() {
        context.push(format!("Country: {bio_country_str}"));
    }
    if !bio_shoots_str.is_empty() {
        context.push(format!("Shoots: {bio_shoots_str}"));
    }
    context.extend(
        raw_filters
            .iter()
            .filter(|s| !s.trim().is_empty())
            .map(|s| format!("Filter: {s}")),
    );
    context.push(format!(
        "{}–{:02} {}",
        season.0 / 10000,
        season.end_year() % 100,
        season_type.label()
    ));
    if bio_age_min.is_some() || bio_age_max.is_some() {
        context.push(format!("Age as of Jan 31, {}", season.end_year()));
    }
    context.push(format!("Points: {}", q.points_mode.label()));
    context.push(format!(
        "{total} matching players · sorted by {}",
        sort_key.label()
    ));
    let table_context = context.join(" · ");
    let leaders_svg = render_leaders_pts82_svg(&rows);

    let bio_display = crate::query_bio::BioDisplay::load(
        state,
        q.bio_column,
        season.0,
        q.team.as_deref().unwrap_or(""),
        rows.iter().map(|r| r.nhl_id),
    )
    .await;
    bio_query_suffix.push_str(&format!("&bio-column={}", q.bio_column.token()));
    Ok(LeadersTemplate {
        bio_display,
        roster_scope: q.roster.clone().unwrap_or_else(|| "all".into()),
        roster_fetched_at: roster_capture
            .as_ref()
            .map(|r| r.fetched_at.clone())
            .unwrap_or_default(),
        franchise: q.team.unwrap_or_default().to_ascii_uppercase(),
        query_order: q.order.unwrap_or_else(|| "desc".into()),
        query_then: q.then_by.unwrap_or_default(),
        active_label,
        active_season: season.0.to_string(),
        active_season_type: season_type.label().to_owned(),
        source_kind: source_kind.to_owned(),
        source_completeness: source_completeness.to_owned(),
        moneypuck_source_label: moneypuck_source_authority().label,
        empty_kind,
        warning_count,
        warning_kinds,
        result_active_filters,
        rows,
        leaders_svg,
        total,
        empty_title,
        empty_detail,
        empty_recovery,
        warnings,
        active_sort_label: match active_sort_token.as_str() {
            "name" => "Player",
            "position" => "Position",
            "team" => "Team",
            _ => sort_key.label(),
        }
        .to_owned(),
        active_sort: active_sort_token,
        active_pos,
        active_top: top_n,
        rank_start,
        rank_end,
        rank_offset: rank_start - 1,
        pos_chips,
        col_headers,
        active_filters: raw_filters,
        points_mode: q.points_mode.token().to_owned(),
        points_mode_label: q.points_mode.label().to_owned(),
        table_context,
        bio_age_min_str,
        bio_age_max_str,
        bio_birth_year_min_str,
        bio_birth_year_max_str,
        bio_age_reference_date: format!("January 31, {}", season.end_year()),
        bio_draft_min_str,
        bio_draft_max_str,
        bio_height_min_str,
        bio_height_max_str,
        bio_weight_min_str,
        bio_weight_max_str,
        bio_country: bio_country_str,
        bio_shoots: bio_shoots_str,
        bio_active,
        bio_query_suffix,
    })
}

/// Wave 17 fix — partition raw filter strings into the
/// new-pipeline plans (handled by `parse_query`) vs
/// legacy-residue (handled by `icelines_query::combine_filter_exprs` →
/// `parse_filter_expr`). Mirrors the CLI's dispatch.
///
/// Returns `(new_plans, legacy_residue, helpful_errors)`:
///   - `new_plans`: parsed via the new pipeline; eval via
///     `Constraint::matches`.
///   - `legacy_residue`: filter strings the new parser
///     rejected for non-helpful reasons; pass to legacy.
///   - `helpful_errors`: parse errors with helpful
///     diagnostics (IncompatiblePredicate / EmptySet /
///     FeatureNotYet / UnknownWindowUnit / ZeroWindowSize
///     / WindowSizeOutOfRange) — surface these instead
///     of falling through to the legacy parser which
///     would give a worse "no op" error.
pub fn partition_new_pipeline_filters(
    raw: &[String],
) -> (Vec<icelines_query::QueryPlan>, Vec<String>, Vec<String>) {
    let mut plans: Vec<icelines_query::QueryPlan> = Vec::new();
    let mut legacy: Vec<String> = Vec::new();
    let mut helpful: Vec<String> = Vec::new();
    for raw_str in raw {
        match icelines_query::parse_query(icelines_query::FilterInput::Cli(raw_str.clone())) {
            Ok(plan) => plans.push(plan),
            Err(es) => {
                let prefer_new = es.iter().any(|e| {
                    matches!(
                        e,
                        icelines_query::ParseError::IncompatiblePredicate { .. }
                            | icelines_query::ParseError::EmptySet { .. }
                            | icelines_query::ParseError::FeatureNotYet { .. }
                            | icelines_query::ParseError::UnknownWindowUnit { .. }
                            | icelines_query::ParseError::ZeroWindowSize { .. }
                            | icelines_query::ParseError::WindowSizeOutOfRange { .. }
                    )
                });
                if prefer_new {
                    for e in es {
                        helpful.push(format!("--filter {raw_str:?}: {e}"));
                    }
                } else {
                    legacy.push(raw_str.clone());
                }
            }
        }
    }
    (plans, legacy, helpful)
}

/// What `?pos=X` means after parsing.
enum PosFilter {
    /// Single-position filter (C / LW / RW / D / G).
    Exact(Position),
    /// `?pos=F` — forwards = C ∪ LW ∪ RW.
    Forwards,
}

fn parse_position_filter(s: &str) -> Option<PosFilter> {
    match s.to_ascii_uppercase().as_str() {
        "C" => Some(PosFilter::Exact(Position::Center)),
        "LW" => Some(PosFilter::Exact(Position::LeftWing)),
        "RW" => Some(PosFilter::Exact(Position::RightWing)),
        "D" => Some(PosFilter::Exact(Position::Defense)),
        "G" => Some(PosFilter::Exact(Position::Goalie)),
        "F" | "FORWARD" | "FORWARDS" => Some(PosFilter::Forwards),
        _ => None,
    }
}

fn error_page(msg: String) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Html(format!(
            "<!doctype html><html><body><h1>500</h1><p>{msg}</p></body></html>"
        )),
    )
        .into_response()
}

fn count_leader_order(sort: SortKey, a: &LeaderRow, b: &LeaderRow) -> Option<std::cmp::Ordering> {
    use icelines_core::stats_catalog::StatId;
    if matches!(sort, SortKey::Points) {
        return Some(
            b.points
                .cmp(&a.points)
                .then_with(|| b.goals.cmp(&a.goals))
                .then_with(|| a.nhl_id.cmp(&b.nhl_id)),
        );
    }
    let (metric, av, bv) = match sort {
        SortKey::Goals => (StatId::Goals, a.goals, b.goals),
        SortKey::Assists => (StatId::Assists, a.assists, b.assists),
        SortKey::Games => (StatId::Games, a.gp, b.gp),
        _ => return None,
    };
    Some(metric.sort_values_cmp(
        Some(f64::from(av)),
        PlayerId(a.nhl_id),
        Some(f64::from(bv)),
        PlayerId(b.nhl_id),
    ))
}

fn leaders_position_chips(active_pos: &str) -> Vec<crate::templates::PosChip> {
    ["", "C", "LW", "RW", "F", "D", "G"]
        .iter()
        .map(|p| crate::templates::PosChip {
            label: if p.is_empty() {
                "All".to_owned()
            } else {
                (*p).to_owned()
            },
            value: (*p).to_owned(),
            is_active: *p == active_pos,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_ties_use_goals_before_identity_only_for_points_sort() {
        let mut a = leader_fixture();
        let mut b = leader_fixture();
        a.nhl_id = 1;
        b.nhl_id = 2;
        a.goals = 20;
        b.goals = 30;
        assert_eq!(
            count_leader_order(SortKey::Points, &a, &b),
            Some(std::cmp::Ordering::Greater)
        );
        assert_eq!(
            count_leader_order(SortKey::Assists, &a, &b),
            Some(std::cmp::Ordering::Less)
        );
        assert_eq!(
            count_leader_order(SortKey::Games, &a, &b),
            Some(std::cmp::Ordering::Less)
        );
        a.points += 1;
        assert_eq!(
            count_leader_order(SortKey::Points, &a, &b),
            Some(std::cmp::Ordering::Less)
        );
    }

    fn leader_fixture() -> LeaderRow {
        LeaderRow {
            ev_goals: None,
            ev_assists: None,
            nhl_id: 8478402,
            name: "Connor McDavid".to_string(),
            position: "C".to_string(),
            team: "EDM".to_string(),
            gp: 82,
            goals: 64,
            assists: 89,
            points: 153,
            ppg_str: "1.87".to_string(),
            headshot_url: String::new(),
            headshot_fallback_url: String::new(),
            plus_minus_str: "+22".to_string(),
            pim: 36,
            shots: 352,
            shooting_pct_str: "18.2%".to_string(),
            hits_str: "89".to_string(),
            blocks_str: "40".to_string(),
            faceoff_pct_str: "51.9%".to_string(),
            pp_points: 71,
            plus_minus: 22,
            shooting_pct: Some(18.2),
            hits: Some(89),
            blocks: Some(40),
            faceoff_pct: Some(51.9),
            points_per_60_str: "5.1".to_string(),
            goals_per_60_str: "2.1".to_string(),
            assists_per_60_str: "3.0".to_string(),
            hits_per_60_str: "3.0".to_string(),
            blocks_per_60_str: "1.4".to_string(),
            points_per_60: Some(5.1),
            goals_per_60: Some(2.1),
            assists_per_60: Some(3.0),
            hits_per_60: Some(3.0),
            blocks_per_60: Some(1.4),
            points_delta: Some(30),
            points_delta_str: "+30".to_string(),
            points_delta_class: "up".to_string(),
        }
    }

    #[test]
    fn l0_count_leader_order_matches_shared_identity_tiebreak() {
        let mut a = leader_fixture();
        let mut b = leader_fixture();
        a.nhl_id = 1;
        a.name = "Zed".into();
        a.points = 50;
        b.nhl_id = 2;
        b.name = "Alpha".into();
        b.points = 70;
        for metric in [SortKey::Goals, SortKey::Assists, SortKey::Games] {
            assert_eq!(
                count_leader_order(metric, &a, &b),
                Some(std::cmp::Ordering::Less)
            );
            assert_eq!(
                count_leader_order(metric, &b, &a),
                Some(std::cmp::Ordering::Greater)
            );
        }
        assert_eq!(
            count_leader_order(SortKey::Points, &a, &b),
            Some(std::cmp::Ordering::Greater)
        );
        b.points = 50;
        assert_eq!(
            count_leader_order(SortKey::Points, &a, &b),
            Some(std::cmp::Ordering::Less)
        );
        assert_eq!(count_leader_order(SortKey::PointsPerGame, &a, &b), None);
    }

    #[test]
    fn l0_web_leaders_view_round_trips_template_and_json_rows() {
        let rows = vec![leader_fixture()];
        let view = leaders_view_from_template_rows(
            &rows,
            SortKey::Points,
            Season(20242025),
            SeasonType::Regular,
        );

        assert_eq!(view.rows[0].player_id.0, 8478402);
        assert_eq!(view.rows[0].display_name, "Connor McDavid");
        assert_eq!(view.rows[0].team.0, "EDM");
        assert_eq!(view.rows[0].primary.key.0, "points");
        assert_eq!(view.context.window.season.0, 20242025);
        assert_eq!(view.context.window.season_type, SeasonType::Regular);
        assert_eq!(view.context.completeness, Completeness::Complete);
        assert_eq!(view.context.source_state[0].source, SourceKind::Roster);
        assert_eq!(view.context.source_state[0].state, Completeness::Complete);

        let json_rows = leader_json_rows_from_view(&view);
        assert_eq!(json_rows[0].nhl_id, 8478402);
        assert_eq!(json_rows[0].name, "Connor McDavid");
        assert_eq!(json_rows[0].team, "EDM");
        assert_eq!(json_rows[0].team_abbrev, "EDM");
        assert_eq!(json_rows[0].points, 153);
        assert_eq!(json_rows[0].points_per_game, Some(153.0 / 82.0));

        let projected = leader_template_rows_from_view(&view, rows);
        assert_eq!(projected[0].nhl_id, 8478402);
        assert_eq!(projected[0].name, "Connor McDavid");
        assert_eq!(projected[0].gp, 82);
        assert_eq!(projected[0].points, 153);
        assert_eq!(projected[0].ppg_str, "1.87");
        let leaders_svg = render_leaders_pts82_svg(&projected);

        let html = LeadersTemplate {
            bio_display: Default::default(),
            roster_scope: "all".into(),
            roster_fetched_at: String::new(),
            franchise: String::new(),
            query_order: "desc".into(),
            query_then: String::new(),
            active_label: "2024-25 regular".to_string(),
            active_season: "20242025".to_string(),
            active_season_type: "regular".to_string(),
            source_kind: "roster".to_string(),
            source_completeness: "complete".to_string(),
            moneypuck_source_label: moneypuck_source_authority().label,
            empty_kind: "-".to_string(),
            warning_count: 0,
            warning_kinds: "-".to_string(),
            result_active_filters: "-".to_string(),
            rows: projected,
            leaders_svg,
            total: 1,
            empty_title: String::new(),
            empty_detail: String::new(),
            empty_recovery: Vec::new(),
            warnings: Vec::new(),
            active_sort_label: "Points".to_string(),
            active_sort: "points".to_string(),
            active_pos: String::new(),
            active_top: 1,
            rank_start: 1,
            rank_end: 1,
            rank_offset: 0,
            pos_chips: Vec::new(),
            col_headers: Vec::new(),
            active_filters: Vec::new(),
            points_mode: "all".to_owned(),
            points_mode_label: "All situations".to_owned(),
            table_context: String::new(),
            bio_age_min_str: String::new(),
            bio_age_max_str: String::new(),
            bio_birth_year_min_str: String::new(),
            bio_birth_year_max_str: String::new(),
            bio_age_reference_date: "January 31, 2027".to_owned(),
            bio_draft_min_str: String::new(),
            bio_draft_max_str: String::new(),
            bio_height_min_str: String::new(),
            bio_height_max_str: String::new(),
            bio_weight_min_str: String::new(),
            bio_weight_max_str: String::new(),
            bio_country: String::new(),
            bio_shoots: String::new(),
            bio_active: false,
            bio_query_suffix: String::new(),
        }
        .render()
        .expect("leaders template renders");
        assert!(html.contains(r#"data-nhl-id="8478402""#));
        assert!(html.contains(r#"data-team-abbrev="EDM""#));
        assert!(html.contains(r#"data-points="153""#));
        assert!(html.contains(r#"data-active-season="20242025""#));
        assert!(html.contains(r#"data-active-season-type="regular""#));
        assert!(html.contains(r#"data-source-kind="roster""#));
        assert!(html.contains(r#"data-source-completeness="complete""#));
        assert!(html.contains("MoneyPuck skater xG: optional snapshot source"));
        assert!(html.contains(r#"data-empty-kind="-""#));
        assert!(html.contains(r#"data-warning-count="0""#));
        assert!(html.contains(r#"data-warning-kinds="-""#));
        assert!(html.contains(r#"data-result-total="1""#));
        assert!(html.contains(r#"data-result-returned="1""#));
        assert!(html.contains(r#"data-result-top="1""#));
        assert!(html.contains(r#"data-result-sort="points""#));
        assert!(html.contains(r#"data-result-active-filters="-""#));
        assert!(html.contains("leaders-svg-chart"));
        assert!(html.contains("Pts/82 leaders"));
        assert!(html.contains(r#"<rect x="190""#));
    }

    #[test]
    fn l0_web_leaders_template_renders_empty_warning_recovery() {
        let mut view = leaders_view_from_template_rows(
            &[],
            SortKey::Points,
            Season(20242025),
            SeasonType::Regular,
        );
        apply_leaders_warning_state(&mut view, "G");
        let empty = view.empty_state.as_ref().expect("empty state");

        let html = LeadersTemplate {
            bio_display: Default::default(),
            roster_scope: "all".into(),
            roster_fetched_at: String::new(),
            franchise: String::new(),
            query_order: "desc".into(),
            query_then: String::new(),
            active_label: "2024-25 regular".to_string(),
            active_season: "20242025".to_string(),
            active_season_type: "regular".to_string(),
            source_kind: "roster".to_string(),
            source_completeness: "complete".to_string(),
            moneypuck_source_label: moneypuck_source_authority().label,
            empty_kind: empty_kind_label(empty.kind).to_string(),
            warning_count: view.warnings.len(),
            warning_kinds: view
                .warnings
                .iter()
                .map(|warning| warning_kind_label(warning.kind))
                .collect::<Vec<_>>()
                .join(";"),
            result_active_filters: "-".to_string(),
            rows: Vec::new(),
            leaders_svg: None,
            total: 0,
            empty_title: empty.title.clone(),
            empty_detail: empty.detail.clone().unwrap_or_default(),
            empty_recovery: recovery_links(&empty.recovery),
            warnings: template_warnings(&view.warnings),
            active_sort_label: "Points".to_string(),
            active_sort: "points".to_string(),
            active_pos: "G".to_string(),
            active_top: 5,
            rank_start: 1,
            rank_end: 5,
            rank_offset: 0,
            pos_chips: Vec::new(),
            col_headers: Vec::new(),
            active_filters: Vec::new(),
            points_mode: "all".to_owned(),
            points_mode_label: "All situations".to_owned(),
            table_context: String::new(),
            bio_age_min_str: String::new(),
            bio_age_max_str: String::new(),
            bio_birth_year_min_str: String::new(),
            bio_birth_year_max_str: String::new(),
            bio_age_reference_date: "January 31, 2027".to_owned(),
            bio_draft_min_str: String::new(),
            bio_draft_max_str: String::new(),
            bio_height_min_str: String::new(),
            bio_height_max_str: String::new(),
            bio_weight_min_str: String::new(),
            bio_weight_max_str: String::new(),
            bio_country: String::new(),
            bio_shoots: String::new(),
            bio_active: false,
            bio_query_suffix: String::new(),
        }
        .render()
        .expect("leaders empty recovery template renders");

        assert!(
            html.contains("The leaders surface is skater-only; use goalies for goalie leaders.")
        );
        assert!(html.contains("<h2>No skater leaders</h2>"));
        assert!(html.contains(r#"data-empty-kind="no_rows""#));
        assert!(html.contains(r#"data-warning-count="1""#));
        assert!(html.contains(r#"data-warning-kinds="unsupported_filter""#));
        assert!(html.contains(r#"data-warning-kind="unsupported_filter""#));
        assert!(html.contains(r#"<a href="/goalies""#));
        assert!(html.contains("Open goalie leaders"));
    }

    #[test]
    fn l0_web_leaders_goalie_filter_sets_empty_warning_state() {
        let mut view = leaders_view_from_template_rows(
            &[],
            SortKey::Points,
            Season(20242025),
            SeasonType::Regular,
        );
        apply_leaders_warning_state(&mut view, "G");

        assert!(view.rows.is_empty());
        assert_eq!(view.empty_state.as_ref().unwrap().kind, EmptyKind::NoRows);
        assert_eq!(
            view.empty_state.as_ref().unwrap().title,
            "No skater leaders"
        );
        assert_eq!(view.warnings[0].kind, WarningKind::UnsupportedFilter);
        assert_eq!(
            view.warnings[0].message,
            "The leaders surface is skater-only; use goalies for goalie leaders."
        );
    }

    #[test]
    fn l0_web_leaders_position_chips_include_goalie_recovery_filter() {
        let chips = leaders_position_chips("G");
        let goalie_chip = chips
            .iter()
            .find(|chip| chip.value == "G")
            .expect("leaders position chips expose goalie recovery filter");

        assert_eq!(goalie_chip.label, "G");
        assert!(goalie_chip.is_active);
        assert_eq!(
            chips
                .iter()
                .map(|chip| chip.value.as_str())
                .collect::<Vec<_>>(),
            vec!["", "C", "LW", "RW", "F", "D", "G"]
        );
    }

    #[test]
    fn l0_web_leaders_active_position_control_exposes_current_route_state() {
        let html = LeadersTemplate {
            bio_display: Default::default(),
            roster_scope: "all".into(),
            roster_fetched_at: String::new(),
            franchise: String::new(),
            query_order: "desc".into(),
            query_then: String::new(),
            active_label: "2024-25 regular".to_string(),
            active_season: "20242025".to_string(),
            active_season_type: "regular".to_string(),
            source_kind: "roster".to_string(),
            source_completeness: "complete".to_string(),
            moneypuck_source_label: moneypuck_source_authority().label,
            empty_kind: "-".to_string(),
            warning_count: 0,
            warning_kinds: "-".to_string(),
            result_active_filters: "-".to_string(),
            rows: Vec::new(),
            leaders_svg: None,
            total: 0,
            empty_title: String::new(),
            empty_detail: String::new(),
            empty_recovery: Vec::new(),
            warnings: Vec::new(),
            active_sort_label: "Points".to_string(),
            active_sort: "points".to_string(),
            active_pos: "G".to_string(),
            active_top: 5,
            rank_start: 1,
            rank_end: 5,
            rank_offset: 0,
            pos_chips: leaders_position_chips("G"),
            col_headers: Vec::new(),
            active_filters: Vec::new(),
            points_mode: "all".to_owned(),
            points_mode_label: "All situations".to_owned(),
            table_context: String::new(),
            bio_age_min_str: String::new(),
            bio_age_max_str: String::new(),
            bio_birth_year_min_str: String::new(),
            bio_birth_year_max_str: String::new(),
            bio_age_reference_date: "January 31, 2027".to_owned(),
            bio_draft_min_str: String::new(),
            bio_draft_max_str: String::new(),
            bio_height_min_str: String::new(),
            bio_height_max_str: String::new(),
            bio_weight_min_str: String::new(),
            bio_weight_max_str: String::new(),
            bio_country: String::new(),
            bio_shoots: String::new(),
            bio_active: false,
            bio_query_suffix: String::new(),
        }
        .render()
        .expect("leaders template renders active position chip state");

        assert!(html.contains(r#"value="G" selected"#));
        assert!(html.contains("Applied query filters"));
        assert!(html.contains("Goalies (The Crease)"));
    }
}
