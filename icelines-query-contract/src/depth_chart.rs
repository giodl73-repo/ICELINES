use crate::player_view::PlayerView;
use crate::season::Season;
use icelines_domain_kit::identity::PlayerId;
use icelines_domain_kit::{
    season_stats::MIN_GP,
    teams::{Position, TeamAbbr},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub struct DepthChartBuilder;

/// Extract the renderable fields a depth chart cares about from a
/// `PlayerView`. The `team` parameter is provided explicitly so callers
/// (notably `build_views_with_swap`) can override it for a hypothetical
/// trade slot — see that function's rustdoc.
fn slot_from_view(view: &PlayerView<'_>, team: TeamAbbr) -> DepthChartSlot {
    DepthChartSlot {
        player_id: view.identity.id,
        full_name: view.identity.full_name.clone(),
        name_normalized: view.identity.name_normalized.clone(),
        team,
        position: view.position(),
        pace_82: view.pace_82(),
        goals_per_82: view.goals_per_82(),
        gp: Some(view.gp()),
        goals: Some(view.goals()),
        assists: Some(view.assists()),
        points: Some(view.points()),
        headshot_canonical_url: view.identity.headshot_canonical_url.clone(),
    }
}

/// Pace_82 sort key matching the pace leaderboard: descending
/// pace_82, with `None` sorted last. Used to order players in the
/// greedy slot assignment.
fn pace_sort_key(view: &PlayerView<'_>) -> std::cmp::Reverse<i64> {
    // Multiply by a constant to preserve sub-decimal ordering as i64 for stable Reverse.
    let raw = view.pace_82().unwrap_or(f64::NEG_INFINITY);
    std::cmp::Reverse((raw * 1_000.0) as i64)
}

impl DepthChartBuilder {
    /// Build a depth chart for one team from `PlayerView`s.
    ///
    /// Position assignment is greedy (best-pace-first):
    /// 1. Sort by pace_82 descending (None sorts last).
    /// 2. For each view, assign to the position slot with fewest
    ///    players so far (ties → primary forward position).
    /// 3. Players below MIN_GP → `below_min_gp` list.
    /// 4. Excess players → `unplaced` list.
    ///
    /// Hart.5c.1: replaces the legacy `build(Vec<Player>)` signature.
    /// Multi-position eligibility was never populated on the live path
    /// (see `design/specs/depth-chart.md:197`); the new path uses primary
    /// position only.
    pub fn build_views(team: TeamAbbr, season: Season, views: &[PlayerView<'_>]) -> DepthChart {
        let mut sorted: Vec<&PlayerView<'_>> = views.iter().collect();
        sorted.sort_by_key(|v| pace_sort_key(v));

        let mut fwd_slots: HashMap<Position, Vec<DepthChartSlot>> = HashMap::new();
        let mut def_slots: Vec<DepthChartSlot> = Vec::new();
        let mut below_min: Vec<DepthChartSlot> = Vec::new();
        let mut unplaced: Vec<DepthChartSlot> = Vec::new();

        for view in sorted {
            let slot = slot_from_view(view, team.clone());
            if view.gp() < MIN_GP {
                below_min.push(slot);
                continue;
            }
            let pos = view.position();
            if pos.is_forward() {
                fwd_slots.entry(pos).or_default().push(slot);
            } else if pos.is_defense() {
                def_slots.push(slot);
            } else {
                unplaced.push(slot);
            }
        }

        let none3: [Option<DepthChartSlot>; 3] = [None, None, None];
        let mut forward_lines: Vec<[Option<DepthChartSlot>; 3]> =
            vec![none3.clone(), none3.clone(), none3.clone(), none3];
        let order = [Position::LeftWing, Position::Center, Position::RightWing];
        for (slot_idx, pos) in order.iter().enumerate() {
            let players_at_pos = fwd_slots.remove(pos).unwrap_or_default();
            for (line_idx, slot) in players_at_pos.into_iter().enumerate() {
                if line_idx < 4 {
                    forward_lines[line_idx][slot_idx] = Some(slot);
                } else {
                    unplaced.push(slot);
                }
            }
        }

        let none2: [Option<DepthChartSlot>; 2] = [None, None];
        let mut defense_pairs: Vec<[Option<DepthChartSlot>; 2]> =
            vec![none2.clone(), none2.clone(), none2];
        for (i, slot) in def_slots.into_iter().enumerate() {
            let pair = i / 2;
            let pair_slot = i % 2;
            if pair < 3 {
                defense_pairs[pair][pair_slot] = Some(slot);
            } else {
                unplaced.push(slot);
            }
        }

        DepthChart {
            team,
            season,
            forward_lines,
            defense_pairs,
            unplaced,
            below_min_gp: below_min,
        }
    }

    /// Build a hypothetical depth chart for `team` after swapping
    /// `swap_out_id` out and `swap_in` in.
    ///
    /// **IMPORTANT — hypothetical contract**: the returned chart's slot
    /// for `swap_in` will have `team == <destination team>`, NOT
    /// `swap_in.team()` (which reports the player's actual current team).
    /// Any downstream consumer that joins back to the repo via
    /// `(player_id, team)` will mismatch on the swap-in slot. Renderers
    /// that need ground-truth team membership must read from
    /// `repo.view(slot.player_id, season, season_type).team()`, not from
    /// `slot.team`.
    pub fn build_views_with_swap<'a>(
        team: TeamAbbr,
        season: Season,
        base_views: &[PlayerView<'a>],
        swap_in: PlayerView<'a>,
        swap_out_id: PlayerId,
    ) -> DepthChart {
        let mut filtered: Vec<PlayerView<'a>> = base_views
            .iter()
            .filter(|v| v.identity.id != swap_out_id)
            .cloned()
            .collect();
        filtered.push(swap_in);
        Self::build_views(team, season, &filtered)
    }
}

/// One filled slot in a `DepthChart`. Owned, model-decoupled — the
/// builder copies the displayed fields out of each `PlayerView` so the
/// chart survives drops of the source `StatsRepository` (Hart.5c.1
/// design D1, Option B).
///
/// `team` is the destination team in `build_views_with_swap` and may
/// not match the underlying view's `team()` for the swap-in slot — see
/// `DepthChartBuilder::build_views_with_swap` rustdoc.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepthChartSlot {
    pub player_id: PlayerId,
    pub full_name: String,
    pub name_normalized: String,
    pub team: TeamAbbr,
    pub position: Position,
    pub pace_82: Option<f64>,
    pub goals_per_82: Option<f64>,
    pub gp: Option<u32>,
    #[serde(default)]
    pub goals: Option<u32>,
    #[serde(default)]
    pub assists: Option<u32>,
    #[serde(default)]
    pub points: Option<u32>,
    pub headshot_canonical_url: Option<String>,
}

/// A depth chart for one NHL team.
/// forward_lines: 4 rows × 3 slots (LW=0, C=1, RW=2), None = unfilled.
/// defense_pairs: 3 rows × 2 slots, None = unfilled.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepthChart {
    pub team: TeamAbbr,
    pub season: Season,
    pub forward_lines: Vec<[Option<DepthChartSlot>; 3]>, // 4 rows
    pub defense_pairs: Vec<[Option<DepthChartSlot>; 2]>, // 3 rows
    pub unplaced: Vec<DepthChartSlot>,
    pub below_min_gp: Vec<DepthChartSlot>,
}
