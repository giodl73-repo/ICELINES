//! Shared date-window scoring rows, filters, and sort chains.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoringRow {
    pub player_id: u32,
    pub name: String,
    pub position: String,
    pub games: u32,
    pub goals: u32,
    pub assists: u32,
    pub points: u32,
    pub ev_points: u32,
    pub pp_points: u32,
    pub sh_points: u32,
    pub points_per_game: f64,
    pub ev_points_per_game: f64,
    pub points_rank: usize,
    pub ev_points_rank: usize,
}

pub const SCORING_COLUMNS: &[(&str, &str)] = &[
    ("points-rank", "P rank"),
    ("name", "Player"),
    ("position", "Pos"),
    ("games", "GP"),
    ("goals", "G"),
    ("assists", "A"),
    ("points", "P"),
    ("ev-points", "EV P"),
    ("ev-rank", "EV rank"),
    ("ppg", "P/G"),
    ("ev-ppg", "EVP/G"),
    ("pp-points", "PP P"),
    ("sh-points", "SH P"),
];
pub fn valid_scoring_sort(sort: &str) -> bool {
    SCORING_COLUMNS.iter().any(|(key, _)| *key == sort)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoringFilter {
    #[serde(default)]
    pub then_by: String,
    pub position: String,
    pub roster_scope: String,
    pub sort: String,
    #[serde(default = "descending")]
    pub order: String,
}
fn descending() -> String {
    "desc".into()
}
impl Default for ScoringFilter {
    fn default() -> Self {
        Self {
            then_by: String::new(),
            position: String::new(),
            roster_scope: "all".into(),
            sort: "points".into(),
            order: descending(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SortTerm {
    pub key: String,
    pub order: String,
}

pub fn parse_sort_chain(
    primary: &str,
    order: &str,
    then_by: &str,
    valid: impl Fn(&str) -> bool,
) -> Result<Vec<SortTerm>, String> {
    let mut chain = vec![SortTerm {
        key: primary.into(),
        order: order.into(),
    }];
    if !then_by.trim().is_empty() {
        for term in then_by.split(',') {
            let (key, order) = term.trim().split_once(':').unwrap_or((term.trim(), "desc"));
            chain.push(SortTerm {
                key: key.trim().into(),
                order: order.trim().into(),
            });
        }
    }
    let mut seen = BTreeSet::new();
    if chain.len() > 32 {
        return Err("too many sort columns".into());
    }
    for term in &chain {
        if !valid(&term.key) {
            return Err(format!("unsupported sort column: {}", term.key));
        }
        if !matches!(term.order.as_str(), "asc" | "desc") {
            return Err("order must be asc or desc".into());
        }
        if !seen.insert(term.key.clone()) {
            return Err(format!("duplicate sort column: {}", term.key));
        }
    }
    Ok(chain)
}
impl ScoringFilter {
    pub fn sort_chain(&self) -> Result<Vec<SortTerm>, String> {
        parse_sort_chain(&self.sort, &self.order, &self.then_by, valid_scoring_sort)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !matches!(self.position.as_str(), "" | "F" | "C" | "LW" | "RW" | "D") {
            return Err("position must be F, C, LW, RW or D (or blank for all skaters)".into());
        }
        if !matches!(self.roster_scope.as_str(), "all" | "current" | "former") {
            return Err("roster scope must be all, current or former".into());
        }
        self.sort_chain()?;
        Ok(())
    }
}

/// Filter player rows, then recompute competition ranks within the selected
/// population. Roster membership never changes which historical games count.
pub fn select_scoring_rows(
    mut rows: Vec<ScoringRow>,
    filter: &ScoringFilter,
    current_roster: Option<&BTreeSet<u32>>,
) -> Result<Vec<ScoringRow>, String> {
    filter.validate()?;
    if filter.roster_scope != "all" && current_roster.is_none() {
        return Err(
            "current-roster evidence unavailable; refresh the roster before applying this scope"
                .into(),
        );
    }
    rows.retain(|r| {
        let position = match r.position.as_str() {
            "L" => "LW",
            "R" => "RW",
            p => p,
        };
        let position_matches = match filter.position.as_str() {
            "" => true,
            "F" => matches!(position, "C" | "LW" | "RW" | "F"),
            p => p == position,
        };
        let on_roster = current_roster.is_some_and(|ids| ids.contains(&r.player_id));
        position_matches
            && match filter.roster_scope.as_str() {
                "current" => on_roster,
                "former" => !on_roster,
                _ => true,
            }
    });
    let counts: Vec<_> = rows.iter().map(|r| (r.points, r.ev_points)).collect();
    for r in &mut rows {
        if r.games == 0 {
            return Err("per-game scoring requires at least one game".into());
        }
        r.points_per_game = f64::from(r.points) / f64::from(r.games);
        r.ev_points_per_game = f64::from(r.ev_points) / f64::from(r.games);
        r.points_rank = 1 + counts.iter().filter(|(p, _)| *p > r.points).count();
        r.ev_points_rank = 1 + counts.iter().filter(|(_, ev)| *ev > r.ev_points).count();
    }
    let chain = filter.sort_chain()?;
    rows.sort_by(|a, b| {
        let primary = {
            let mut result = std::cmp::Ordering::Equal;
            for term in &chain {
                let ascending = match term.key.as_str() {
                    "name" => a.name.cmp(&b.name),
                    "position" => a.position.cmp(&b.position),
                    "games" => a.games.cmp(&b.games),
                    "goals" => a.goals.cmp(&b.goals),
                    "assists" => a.assists.cmp(&b.assists),
                    "ev-points" => a.ev_points.cmp(&b.ev_points),
                    "pp-points" => a.pp_points.cmp(&b.pp_points),
                    "sh-points" => a.sh_points.cmp(&b.sh_points),
                    "points-rank" => a.points_rank.cmp(&b.points_rank),
                    "ev-rank" => a.ev_points_rank.cmp(&b.ev_points_rank),
                    "ppg" => a.points_per_game.total_cmp(&b.points_per_game),
                    "ev-ppg" => a.ev_points_per_game.total_cmp(&b.ev_points_per_game),
                    _ => a.points.cmp(&b.points),
                };
                let primary = if term.order == "desc" {
                    ascending.reverse()
                } else {
                    ascending
                };
                if primary != std::cmp::Ordering::Equal {
                    result = primary;
                    break;
                }
            }
            result
        };
        primary
            .then_with(|| b.points.cmp(&a.points))
            .then_with(|| b.goals.cmp(&a.goals))
            .then_with(|| a.player_id.cmp(&b.player_id))
    });
    Ok(rows)
}
