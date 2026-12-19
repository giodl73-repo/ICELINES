//! Shared skater leaderboard projections.

use chrono::{Datelike, NaiveDate};
use icelines_domain_kit::{
    identity::PlayerId,
    metrics::{MetricCell, MetricUnit, MetricValue, SemanticToken, StatKey, ValuePrecision},
    teams::{Position, TeamAbbr},
};
use serde::{Deserialize, Serialize};

use crate::player_read::{PlayerRead, PlayerReadSource};
use crate::season::Season;
use crate::season_read::{SeasonStatsRead, SeasonStatsReadExt};
use crate::season_stats::SeasonType;
use crate::stats_catalog::{StatId, StatUnit};
use crate::view_context::{
    AppliedFilter, Completeness, EmptyKind, EmptyState, SortDirection, SortKey, SortState,
    SourceKind, SourceState, ViewContext, ViewWarning, ViewWindow,
};

/// Repository inputs for the default skater pace leaderboard.
pub trait SkaterLeaderboardRepository {
    fn has_window(&self, season: Season, season_type: SeasonType) -> bool;
    fn skaters(
        &self,
        season: Season,
        season_type: SeasonType,
    ) -> impl Iterator<Item = impl PlayerReadSource> + '_;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeadersView {
    pub context: ViewContext,
    pub kind: LeaderKind,
    pub applied_filters: Vec<AppliedFilter>,
    pub sort: Option<SortState>,
    pub rows: Vec<LeaderRow>,
    pub empty_state: Option<EmptyState>,
    pub warnings: Vec<ViewWarning>,
}

impl LeadersView {
    pub fn new(context: ViewContext, kind: LeaderKind) -> Self {
        Self {
            context,
            kind,
            applied_filters: Vec::new(),
            sort: None,
            rows: Vec::new(),
            empty_state: None,
            warnings: Vec::new(),
        }
    }

    pub fn skater_pace(
        repo: &impl SkaterLeaderboardRepository,
        season: Season,
        season_type: SeasonType,
    ) -> Self {
        let has_window = repo.has_window(season, season_type);
        let mut rows: Vec<_> = repo.skaters(season, season_type).collect();
        rows.sort_by(|a, b| {
            b.player_read()
                .stats
                .pace_sort_key()
                .total_cmp(&a.player_read().stats.pace_sort_key())
        });

        let mut view = Self::from_player_views(
            view_context(season, season_type, has_window),
            LeaderKind::Skaters,
            rows,
        );
        view.sort = Some(SortState {
            key: SortKey::from("pace_82"),
            label: "Pace 82".to_string(),
            direction: SortDirection::Desc,
        });

        if view.rows.is_empty() {
            view.empty_state = Some(EmptyState {
                kind: if has_window {
                    EmptyKind::NoRows
                } else {
                    EmptyKind::MissingSource
                },
                title: if has_window {
                    "No skaters".to_string()
                } else {
                    "Missing skater data".to_string()
                },
                detail: Some(if has_window {
                    "No skater rows are loaded for this season/type.".to_string()
                } else {
                    "The requested season/type window is not loaded.".to_string()
                }),
                recovery: Vec::new(),
            });
        }

        view
    }

    pub fn from_player_views<P: PlayerReadSource>(
        context: ViewContext,
        kind: LeaderKind,
        rows: impl IntoIterator<Item = P>,
    ) -> Self {
        Self::from_player_views_with_primary(context, kind, rows, |player| {
            default_primary_metric(&player.player_read())
        })
    }

    pub fn from_player_views_with_primary<P: PlayerReadSource>(
        context: ViewContext,
        kind: LeaderKind,
        rows: impl IntoIterator<Item = P>,
        primary: impl Fn(&P) -> MetricCell,
    ) -> Self {
        let season = context.window.season;
        let mut view = Self::new(context, kind);
        view.rows = rows
            .into_iter()
            .enumerate()
            .map(|(idx, player)| {
                leader_row(
                    season,
                    idx as u32 + 1,
                    &player.player_read(),
                    primary(&player),
                )
            })
            .collect();
        if view.rows.is_empty() {
            view.empty_state = Some(EmptyState {
                kind: EmptyKind::NoRows,
                title: "No leaders".to_string(),
                detail: Some("No leader rows matched the current filters.".to_string()),
                recovery: Vec::new(),
            });
        }
        view
    }
}

fn view_context(season: Season, season_type: SeasonType, has_window: bool) -> ViewContext {
    let mut context = ViewContext::new(ViewWindow::new(season, season_type));
    if !has_window {
        context.completeness = Completeness::Unavailable;
        context
            .source_state
            .push(SourceState::missing(SourceKind::Roster));
    }
    context
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeaderKind {
    Skaters,
    Goalies,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeaderRow {
    pub rank: u32,
    pub player_id: PlayerId,
    pub display_name: String,
    pub team: TeamAbbr,
    pub position: Position,
    pub primary: MetricCell,
    pub secondary: Vec<MetricCell>,
    pub catalog_metrics: Vec<MetricCell>,
    pub tokens: Vec<SemanticToken>,
}

fn leader_row(
    season: Season,
    rank: u32,
    player: &PlayerRead<'_, impl SeasonStatsRead + ?Sized>,
    primary: MetricCell,
) -> LeaderRow {
    LeaderRow {
        rank,
        player_id: player.identity.id,
        display_name: player.identity.full_name.clone(),
        team: player
            .team()
            .cloned()
            .unwrap_or_else(|| TeamAbbr("UNK".to_string())),
        position: player.position(),
        primary,
        secondary: vec![
            MetricCell {
                key: StatKey::from("age"),
                label: "Age".to_string(),
                value: player_age_for_season(player, season)
                    .map(|age| MetricValue::Integer(age as i64))
                    .unwrap_or(MetricValue::Missing),
                unit: MetricUnit::Count,
                precision: ValuePrecision::Integer,
                token: None,
            },
            metric_int("gp", "GP", player.stats.gp() as i64, MetricUnit::Games),
            metric_int("goals", "G", player.stats.goals() as i64, MetricUnit::Goals),
            metric_int(
                "assists",
                "A",
                player.stats.assists() as i64,
                MetricUnit::Assists,
            ),
            metric_int(
                "points",
                "PTS",
                player.stats.points() as i64,
                MetricUnit::Points,
            ),
            metric_decimal(
                "ppg",
                "PPG",
                player.stats.pace_82().map(|pace| pace / 82.0),
                MetricUnit::PerGame,
                ValuePrecision::ThreeDecimals,
                None,
            ),
            metric_decimal(
                "pts_per_82",
                "Pts/82",
                player.stats.pace_82(),
                MetricUnit::Per82,
                ValuePrecision::OneDecimal,
                None,
            ),
            metric_decimal(
                "goals_per_82",
                "G/82",
                player.stats.goals_per_82(),
                MetricUnit::Per82,
                ValuePrecision::OneDecimal,
                None,
            ),
        ],
        catalog_metrics: catalog_metrics(player),
        tokens: if player.stats.pace_score().is_some() {
            vec![SemanticToken::SupportingEvidence]
        } else {
            vec![SemanticToken::SourcePartial]
        },
    }
}

fn catalog_metrics(player: &PlayerRead<'_, impl SeasonStatsRead + ?Sized>) -> Vec<MetricCell> {
    StatId::all()
        .iter()
        .map(|sid| {
            let value = sid
                .read(player.stats)
                .map(metric_value_for_stat_unit(sid.unit()))
                .unwrap_or(MetricValue::Missing);
            MetricCell {
                key: StatKey::from(sid.cli_key()),
                label: sid.short_label().to_string(),
                value,
                unit: metric_unit_for_stat_unit(sid.unit()),
                precision: precision_for_stat_unit(sid.unit()),
                token: None,
            }
        })
        .collect()
}

fn metric_value_for_stat_unit(unit: StatUnit) -> impl Fn(f64) -> MetricValue {
    move |value| match unit {
        StatUnit::Count | StatUnit::Seconds => MetricValue::Integer(value as i64),
        StatUnit::Pct | StatUnit::Per60 | StatUnit::Rate | StatUnit::Inverted => {
            MetricValue::Decimal(value)
        }
    }
}

fn metric_unit_for_stat_unit(unit: StatUnit) -> MetricUnit {
    match unit {
        StatUnit::Count => MetricUnit::Count,
        StatUnit::Pct => MetricUnit::Percentage,
        StatUnit::Per60 => MetricUnit::PerGame,
        StatUnit::Seconds => MetricUnit::Seconds,
        StatUnit::Rate | StatUnit::Inverted => MetricUnit::Score,
    }
}

fn precision_for_stat_unit(unit: StatUnit) -> ValuePrecision {
    match unit {
        StatUnit::Count | StatUnit::Seconds => ValuePrecision::Integer,
        StatUnit::Pct => ValuePrecision::PercentOneDecimal,
        StatUnit::Per60 | StatUnit::Rate | StatUnit::Inverted => ValuePrecision::TwoDecimals,
    }
}

fn player_age_for_season(
    player: &PlayerRead<'_, impl SeasonStatsRead + ?Sized>,
    season: Season,
) -> Option<u8> {
    let birth_date = player.identity.bio.birth_date.as_deref()?;
    let birth_date = NaiveDate::parse_from_str(birth_date, "%Y-%m-%d").ok()?;
    let as_of = NaiveDate::from_ymd_opt(season.end_year() as i32, 1, 31)?;
    let mut age = as_of.year() - birth_date.year();
    if (as_of.month(), as_of.day()) < (birth_date.month(), birth_date.day()) {
        age -= 1;
    }
    u8::try_from(age).ok()
}

fn default_primary_metric(player: &PlayerRead<'_, impl SeasonStatsRead + ?Sized>) -> MetricCell {
    metric_decimal(
        "pace_82",
        "Pace 82",
        player.stats.pace_82(),
        MetricUnit::Per82,
        ValuePrecision::OneDecimal,
        Some(SemanticToken::DecisionHighlight),
    )
}

fn metric_int(key: &str, label: &str, value: i64, unit: MetricUnit) -> MetricCell {
    MetricCell {
        key: StatKey::from(key),
        label: label.to_string(),
        value: MetricValue::Integer(value),
        unit,
        precision: ValuePrecision::Integer,
        token: None,
    }
}

fn metric_decimal(
    key: &str,
    label: &str,
    value: Option<f64>,
    unit: MetricUnit,
    precision: ValuePrecision,
    token: Option<SemanticToken>,
) -> MetricCell {
    MetricCell {
        key: StatKey::from(key),
        label: label.to_string(),
        value: value
            .map(MetricValue::Decimal)
            .unwrap_or(MetricValue::Missing),
        unit,
        precision,
        token,
    }
}
