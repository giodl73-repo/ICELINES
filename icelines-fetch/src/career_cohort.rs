//! Local store and bundled names for the career leaderboard.

use icelines_query_contract::career_history::{CareerCohort, CareerCohortProvider, CareerHistory};

pub struct LocalCareerCohorts;

impl CareerCohortProvider for LocalCareerCohorts {
    fn player_history(&self, id: u32) -> Option<CareerHistory> {
        crate::career_landing::load_local_store().get(id).cloned()
    }

    fn career_cohort(&self) -> Option<CareerCohort> {
        let store = crate::career_landing::load_local_store();
        if store.is_empty() {
            return None;
        }

        let histories: Vec<_> = store
            .histories
            .into_iter()
            .filter_map(|(pid, history)| pid.parse::<u32>().ok().map(|pid| (pid, history)))
            .collect();
        let pids: Vec<_> = histories.iter().map(|(pid, _)| *pid).collect();
        let names = resolve_names(&pids);
        Some(CareerCohort { histories, names })
    }
}

fn resolve_names(wanted: &[u32]) -> std::collections::HashMap<u32, String> {
    use crate::bundled;
    let want: std::collections::HashSet<u32> = wanted.iter().copied().collect();
    let mut out: std::collections::HashMap<u32, String> = Default::default();
    for season_id in bundled::BUNDLED_SEASONS {
        if let Some(bios) = bundled::get_bios(season_id) {
            for b in bios {
                if want.contains(&b.player_id) {
                    out.entry(b.player_id)
                        .or_insert_with(|| b.skater_full_name.clone());
                }
            }
        }
        if let Some(goalies) = bundled::get_goalie_stats(season_id) {
            for g in goalies {
                if want.contains(&g.player_id) {
                    out.entry(g.player_id)
                        .or_insert_with(|| g.goalie_full_name.clone());
                }
            }
        }
        if out.len() == want.len() {
            break;
        }
    }
    out
}
