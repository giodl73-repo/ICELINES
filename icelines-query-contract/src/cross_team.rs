//! Cross-team ranking metrics.
//!
//! For each player, computes their average line number across the other 31
//! NHL teams — answering: "what line would this player play if they were
//! on any other team?"
//!
//! This is the metric used by the web site for color-coding lineup cards.
//! It differs from the terminal `classify_fit()` which uses absolute pace
//! thresholds.

use icelines_domain_kit::teams::Position;
use std::collections::HashMap;

/// Hart.6.6 / Tape B3 — debug-only homogeneity guard for cross-team
/// aggregation entry points. Walks the view slice once; trips on the
/// first row whose `(season, season_type)` differs from `views[0]`.
/// `caller` shows up in the panic message so a bad consumer site is
/// easy to find. Empty slices are vacuously homogeneous.
#[inline]
fn debug_assert_view_window_homogeneous(
    views: &[crate::player_view::PlayerView<'_>],
    caller: &'static str,
) {
    if cfg!(debug_assertions) {
        if let Some(first) = views.first() {
            let (s, t) = (first.season(), first.season_type());
            for v in views.iter().skip(1) {
                debug_assert!(
                    v.season() == s && v.season_type() == t,
                    "{caller}: views must be type-homogeneous; \
                     first=({s:?}, {t:?}) but found ({other_s:?}, {other_t:?}) for player {pid}",
                    other_s = v.season(),
                    other_t = v.season_type(),
                    pid = v.id().0,
                );
            }
        }
    }
}

/// Which metric to use when ranking players across teams.
///
/// Phase Lindsay L.5.3 added `Custom(StatId)` — depth-rank metric source
/// can be any catalog stat. The existing toggle stays binary (Pace ↔
/// Fantasy); `Custom` is set explicitly (e.g. by a future `--rank-by
/// <cli_key>` CLI flag) and is excluded from the cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScoringMode {
    Pace,    // pts/82 pace (default)
    Fantasy, // Yahoo-style: G×3 A×2 PPG×1 PPA×0.5 SHG×1 SHA×0.5 GWG×0.5 HIT×0.5 BLK×0.5
    Custom(crate::stats_catalog::StatId),
}

impl ScoringMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pace => "Pts/82",
            Self::Fantasy => "FPts",
            // Custom uses the StatId's own short label (catalog-driven).
            Self::Custom(sid) => sid.short_label(),
        }
    }
    /// Binary toggle between Pace and Fantasy. Custom mode falls back
    /// to Pace on toggle (returning to a "safe" default).
    pub fn toggle(self) -> Self {
        match self {
            Self::Pace => Self::Fantasy,
            Self::Fantasy => Self::Pace,
            Self::Custom(_) => Self::Pace,
        }
    }
}

/// Yahoo-style fantasy points for a skater. Realtime stats (hits,
/// blocked_shots) default to 0 when the view's realtime tier is None
/// (cold-start).
pub fn fantasy_score_view(v: &crate::player_view::PlayerView<'_>) -> f64 {
    let totals = &v.stats.totals;
    let pp_ast = (totals.pp_points as i32 - totals.pp_goals as i32).max(0) as f64;
    let sh_ast = (totals.sh_points as i32 - totals.sh_goals as i32).max(0) as f64;
    let hits = v.hits().unwrap_or(0);
    let blocks = v.blocked_shots().unwrap_or(0);
    totals.goals as f64 * 3.0
        + totals.assists as f64 * 2.0
        + totals.pp_goals as f64 * 1.0
        + pp_ast * 0.5
        + totals.sh_goals as f64 * 1.0
        + sh_ast * 0.5
        + totals.gwg as f64 * 0.5
        + hits as f64 * 0.5
        + blocks as f64 * 0.5
}

/// Aggregated strength for one team — top-4 per forward slot + top-6 D.
#[derive(Debug, Clone)]
pub struct TeamStrength {
    pub c_score: f64,
    pub lw_score: f64,
    pub rw_score: f64,
    pub d_score: f64,
    pub total: f64,
    pub c_top: String,
    pub lw_top: String,
    pub rw_top: String,
    pub d_top: String,
}

pub use icelines_domain_kit::lineup::{CrossTeamMetrics, WebFitClass};

/// Rank of a sort_key among a sorted (desc) list. 1-indexed.
fn rank_in(sort_key: f64, sorted_desc: &[f64]) -> u8 {
    let rank = sorted_desc.iter().filter(|&&k| k > sort_key).count() + 1;
    rank.min(255) as u8
}

/// Compute cross-team metrics for every player — Pace scoring (default).
///
/// **Precondition** (Hart.6.6 / Tape B3): all views in `views` MUST belong
/// to the same `(season, season_type)` window. Mixing playoff and regular
/// stats — or two different seasons — corrupts the position-rank
/// aggregates because the league-wide percentile baseline differs per
/// window. The repository key tuple `(PlayerId, Season, SeasonType)`
/// already enforces this at the source; this assertion fences the API
/// boundary against callers building a mixed Vec by hand.
pub fn compute_all_views(views: &[crate::player_view::PlayerView<'_>]) -> Vec<CrossTeamMetrics> {
    compute_all_views_with_mode(views, ScoringMode::Pace)
}

/// Hart.5b2c — PlayerView analog of `compute_all_with_mode`.
///
/// **Precondition**: see `compute_all_views`. `debug_assert!` enforces
/// type-homogeneity in debug builds; release builds trust the caller
/// (the repository key prevents a same-process consumer from violating
/// the precondition through its public API).
pub fn compute_all_views_with_mode(
    views: &[crate::player_view::PlayerView<'_>],
    mode: ScoringMode,
) -> Vec<CrossTeamMetrics> {
    debug_assert_view_window_homogeneous(views, "compute_all_views_with_mode");
    use crate::player_view::PlayerView;

    // Build (team_str, pos) -> sorted scores desc.
    let mut pos_index: HashMap<(String, Position), Vec<f64>> = HashMap::new();
    for v in views {
        let score = match mode {
            ScoringMode::Pace => match v.pace_score() {
                Some(s) => s.sort_key(),
                None => continue,
            },
            ScoringMode::Fantasy => fantasy_score_view(v),
            // Phase Lindsay L.5.3 — None reads skip (parity with Pace).
            ScoringMode::Custom(sid) => match sid.read(v) {
                Some(s) => s,
                None => continue,
            },
        };
        pos_index
            .entry((v.team_display().to_owned(), v.position()))
            .or_default()
            .push(score);
    }
    for vec in pos_index.values_mut() {
        vec.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    }

    let all_teams: Vec<String> = {
        let mut teams: Vec<String> = views.iter().map(|v| v.team_display().to_owned()).collect();
        teams.sort();
        teams.dedup();
        teams
    };

    views
        .iter()
        .map(|v: &PlayerView<'_>| {
            let sort_key = match mode {
                ScoringMode::Pace => match v.pace_score() {
                    Some(s) => s.sort_key(),
                    None => {
                        return CrossTeamMetrics {
                            player_nhl_id: Some(v.id().0),
                            own_line: 255,
                            avg_other_line: 255.0,
                            delta: 0.0,
                        }
                    }
                },
                ScoringMode::Fantasy => fantasy_score_view(v),
                // Phase Lindsay L.5.3 — None propagates to sentinel
                // metrics (parity with Pace's None-skip semantics).
                ScoringMode::Custom(sid) => match sid.read(v) {
                    Some(s) => s,
                    None => {
                        return CrossTeamMetrics {
                            player_nhl_id: Some(v.id().0),
                            own_line: 255,
                            avg_other_line: 255.0,
                            delta: 0.0,
                        }
                    }
                },
            };

            let own_team = v.team_display().to_owned();
            let own_sorted = pos_index
                .get(&(own_team.clone(), v.position()))
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let own_line = rank_in(sort_key, own_sorted);

            let other_ranks: Vec<f32> = all_teams
                .iter()
                .filter(|t| **t != own_team)
                .map(|t| {
                    let other_sorted = pos_index
                        .get(&(t.clone(), v.position()))
                        .map(|v| v.as_slice())
                        .unwrap_or(&[]);
                    rank_in(sort_key, other_sorted) as f32
                })
                .collect();

            let avg_other_line = if other_ranks.is_empty() {
                own_line as f32
            } else {
                other_ranks.iter().sum::<f32>() / other_ranks.len() as f32
            };
            let delta = own_line as f32 - avg_other_line;

            CrossTeamMetrics {
                player_nhl_id: Some(v.id().0),
                own_line,
                avg_other_line,
                delta,
            }
        })
        .collect()
}

/// Hart.5b2c — PlayerView analog of `compute_team_strength`.
///
/// **Precondition** (Hart.6.6): all views in `views` MUST belong to the
/// same `(season, season_type)` window. See `compute_all_views`.
pub fn compute_team_strength_views(
    views: &[crate::player_view::PlayerView<'_>],
    mode: ScoringMode,
) -> HashMap<String, TeamStrength> {
    debug_assert_view_window_homogeneous(views, "compute_team_strength_views");
    let mut groups: HashMap<(String, Position), Vec<(f64, String)>> = HashMap::new();
    for v in views {
        let score = match mode {
            ScoringMode::Fantasy => fantasy_score_view(v),
            ScoringMode::Pace => v.pace_82().unwrap_or(0.0),
            // Phase Lindsay L.5.3 — None → 0.0 (parity with Pace).
            ScoringMode::Custom(sid) => sid.read(v).unwrap_or(0.0),
        };
        groups
            .entry((v.team_display().to_owned(), v.position()))
            .or_default()
            .push((score, v.full_name().to_owned()));
    }
    for g in groups.values_mut() {
        g.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    }

    let all_teams: Vec<String> = groups
        .keys()
        .map(|(t, _)| t.clone())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();

    let mut out = HashMap::new();
    for team in all_teams {
        let c = groups
            .get(&(team.clone(), Position::Center))
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let lw = groups
            .get(&(team.clone(), Position::LeftWing))
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let rw = groups
            .get(&(team.clone(), Position::RightWing))
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let d = groups
            .get(&(team.clone(), Position::Defense))
            .map(|v| v.as_slice())
            .unwrap_or(&[]);

        let c_score = c.iter().take(4).map(|(s, _)| s).sum();
        let lw_score = lw.iter().take(4).map(|(s, _)| s).sum();
        let rw_score = rw.iter().take(4).map(|(s, _)| s).sum();
        let d_score = d.iter().take(6).map(|(s, _)| s).sum();

        out.insert(
            team,
            TeamStrength {
                c_score,
                lw_score,
                rw_score,
                d_score,
                total: c_score + lw_score + rw_score + d_score,
                c_top: c
                    .first()
                    .map(|(_, n)| n.clone())
                    .unwrap_or_else(|| "—".to_owned()),
                lw_top: lw
                    .first()
                    .map(|(_, n)| n.clone())
                    .unwrap_or_else(|| "—".to_owned()),
                rw_top: rw
                    .first()
                    .map(|(_, n)| n.clone())
                    .unwrap_or_else(|| "—".to_owned()),
                d_top: d
                    .first()
                    .map(|(_, n)| n.clone())
                    .unwrap_or_else(|| "—".to_owned()),
            },
        );
    }
    out
}
