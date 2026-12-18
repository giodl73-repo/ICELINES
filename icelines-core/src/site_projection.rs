//! Adapt stored statistics into the static lineup site's render contract.
use crate::{
    cross_team::{compute_all_views, CrossTeamMetrics},
    model::{Position, Season, TeamAbbr},
    scoring::sort_views_by_pace,
    season_stats::SeasonType,
    stats_repository::{PlayerView, StatsRepository},
    view_model::{DepthPlayerSlot, MetricValue, TeamDepthView},
};
use icelines_site_contract::{
    LineupPlayer, SitePlayer, SiteRepository, SiteRoster, SiteTeam, DEF_PAIRS, FWD_LINES,
};
use std::collections::HashMap;

impl SiteRepository for StatsRepository {
    fn site_roster(&self, season: u32, teams: &[&str]) -> SiteRoster {
        let season = Season(season);
        let mut views: Vec<_> = self.skaters(season, SeasonType::Regular).collect();
        sort_views_by_pace(&mut views);
        let metrics: HashMap<u32, CrossTeamMetrics> = compute_all_views(&views)
            .into_iter()
            .filter_map(|metrics| metrics.player_nhl_id.map(|id| (id, metrics)))
            .collect();
        let strength = compute_team_strength_views(&views);
        let teams = teams
            .iter()
            .filter_map(|&team| {
                let roster: Vec<_> = views
                    .iter()
                    .filter(|view| view.team_display() == team)
                    .copied()
                    .collect();
                if roster.is_empty() {
                    return None;
                }
                let depth = TeamDepthView::from_player_views(
                    TeamAbbr(team.to_owned()),
                    season,
                    SeasonType::Regular,
                    &roster,
                );
                let project = |slot: Option<&DepthPlayerSlot>| {
                    slot.map(|slot| LineupPlayer {
                        display_name: slot.display_name().to_owned(),
                        headshot_url: slot.headshot_url().map(ToOwned::to_owned),
                        pace_82: slot.pace_82(),
                        goals_per_82: slot.goals_per_82(),
                        games_played: slot.games_played(),
                        fit: metrics.get(&slot.player_id.0).cloned(),
                    })
                };
                let forward_lines = std::array::from_fn(|index| {
                    let line = depth.forward_lines.get(index);
                    [
                        project(line.and_then(|line| line.left.as_ref())),
                        project(line.and_then(|line| line.center.as_ref())),
                        project(line.and_then(|line| line.right.as_ref())),
                    ]
                });
                let defense_pairs = std::array::from_fn(|index| {
                    let pair = depth.defense_pairs.get(index);
                    [
                        project(pair.and_then(|pair| pair.left.as_ref())),
                        project(pair.and_then(|pair| pair.right.as_ref())),
                    ]
                });
                Some((
                    team.to_owned(),
                    SiteTeam {
                        forward_lines,
                        defense_pairs,
                    },
                ))
            })
            .collect();
        SiteRoster { strength, teams }
    }
}

impl SitePlayer for DepthPlayerSlot {
    fn display_name(&self) -> &str {
        &self.display_name
    }
    fn headshot_url(&self) -> Option<&str> {
        self.headshot_canonical_url.as_deref()
    }
    fn pace_82(&self) -> Option<f64> {
        decimal_metric(self, "pace_82")
    }
    fn goals_per_82(&self) -> Option<f64> {
        decimal_metric(self, "goals_per_82")
    }
    fn games_played(&self) -> Option<i64> {
        integer_metric(self, "gp")
    }
}

fn decimal_metric(slot: &DepthPlayerSlot, key: &str) -> Option<f64> {
    slot.metrics
        .iter()
        .find(|metric| metric.key.0 == key)
        .and_then(|metric| match metric.value {
            MetricValue::Decimal(value) => Some(value),
            MetricValue::Integer(value) => Some(value as f64),
            MetricValue::Text(_) | MetricValue::Missing => None,
        })
}

fn integer_metric(slot: &DepthPlayerSlot, key: &str) -> Option<i64> {
    slot.metrics
        .iter()
        .find(|metric| metric.key.0 == key)
        .and_then(|metric| match metric.value {
            MetricValue::Integer(value) => Some(value),
            MetricValue::Decimal(value) => Some(value.round() as i64),
            MetricValue::Text(_) | MetricValue::Missing => None,
        })
}

fn compute_team_strength_views(views: &[PlayerView<'_>]) -> HashMap<String, f32> {
    let mut map: HashMap<String, HashMap<Position, Vec<f32>>> = HashMap::new();
    for v in views {
        if let Some(pace) = v.pace_82() {
            map.entry(v.team_display().to_owned())
                .or_default()
                .entry(v.position())
                .or_default()
                .push(pace as f32);
        }
    }
    map.iter()
        .map(|(team, pos_map)| {
            let team = team.clone();
            let fwd_pts: f32 = [Position::LeftWing, Position::Center, Position::RightWing]
                .iter()
                .map(|pos| {
                    let mut v = pos_map.get(pos).cloned().unwrap_or_default();
                    v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
                    v.iter().take(FWD_LINES).sum::<f32>()
                })
                .sum();
            let def_pts: f32 = {
                let mut v = pos_map.get(&Position::Defense).cloned().unwrap_or_default();
                v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
                v.iter().take(DEF_PAIRS * 2).sum::<f32>()
            };
            (team.clone(), fwd_pts + def_pts)
        })
        .collect()
}
