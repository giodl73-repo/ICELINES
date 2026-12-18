//! Adapt stored statistics into the static lineup site's render contract.
use crate::{
    cross_team::{compute_all_views, CrossTeamMetrics},
    model::{Position, Season, TeamAbbr},
    scoring::sort_views_by_pace,
    season_stats::SeasonType,
    stats_repository::{PlayerView, StatsRepository},
    view_model::{DepthPlayerSlot, TeamDepthView},
};
use icelines_site_contract::{
    LineupPlayer, SiteRepository, SiteRoster, SiteTeam, DEF_PAIRS, FWD_LINES,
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
                        slot: slot.clone(),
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
