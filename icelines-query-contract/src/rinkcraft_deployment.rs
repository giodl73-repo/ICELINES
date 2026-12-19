//! Descriptive workload, never a unit/station assignment or capability rating.
use icelines_domain_kit::{identity::PlayerId, season::Season};
use crate::{season_stats::SeasonType, season_read::SeasonStatsRead};

pub use icelines_domain_kit::rinkcraft_deployment::{
    build, DeploymentEvidence, UsageInput, UsageRow,
};

pub fn from_read<R: SeasonStatsRead>(r: &R) -> Option<DeploymentEvidence> {
    let (total, strengths, starts) = if let Some(g) = r.goalie() {
        (g.time_on_ice_sec, None, Some(g.games_started))
    } else {
        let t = r.time_on_ice()?;
        (
            t.time_on_ice_sec,
            Some([
                t.ev_time_on_ice_sec,
                t.pp_time_on_ice_sec,
                t.sh_time_on_ice_sec,
            ]),
            None,
        )
    };
    build(UsageInput {
        player_id: r.player_id(),
        season: r.season(),
        season_type: r.season_type(),
        games: r.totals().gp,
        total,
        skater_strengths: strengths,
        goalie_starts: starts,
    })
    .ok()
}

/// Recover exact NHL seconds from an admitted all-strength attribute snapshot.
/// Reject rounded/incomplete ratios rather than inventing missing strength time.
pub fn from_stat_profile(p: &super::rinkcraft_stat_scores::Profile) -> Option<DeploymentEvidence> {
    if !matches!(p.group.as_str(), "Forwards" | "Defense") || p.games == 0 || p.minutes <= 0. {
        return None;
    }
    let values = &p.skater_context.as_ref()?.values;
    let seconds = |v: f64| -> Option<u32> {
        (v.is_finite() && v >= 0. && v <= u32::MAX as f64 && (v - v.round()).abs() <= 1e-6)
            .then(|| v.round() as u32)
    };
    let total = seconds(p.minutes * 60.)?;
    let share = *values.get("pp-share")?;
    if !(0. ..=1.).contains(&share) {
        return None;
    }
    let pp = seconds(total as f64 * share)?;
    let sh = seconds(*values.get("sh-seconds")? * p.games as f64)?;
    let ev = total.checked_sub(pp.checked_add(sh)?)?;
    let mut usage = build(UsageInput {
        player_id: PlayerId(p.player_id),
        season: Season(p.season),
        season_type: SeasonType::Regular,
        games: p.games,
        total,
        skater_strengths: Some([ev, pp, sh]),
        goalie_starts: None,
    })
    .ok()?;
    usage.source_label = "NHL time-on-ice from admitted attribute snapshot".into();
    usage.notes.push("Recovered whole seconds from full-precision all-strength minutes, PP share and SH seconds per appearance; all three inputs are required and EV + PP + SH must equal total time. No rounded display values or team opportunities are used.".into());
    Some(usage)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn input() -> UsageInput {
        UsageInput {
            player_id: PlayerId(1),
            season: Season(20242025),
            season_type: SeasonType::Regular,
            games: 2,
            total: 3600,
            skater_strengths: Some([3000, 600, 0]),
            goalie_starts: None,
        }
    }
    #[test]
    fn usage_keeps_zero_and_uses_appearances_and_player_seconds() {
        let c = build(input()).unwrap();
        assert_eq!(c.rows[0].per_game_display, "30:00");
        assert_eq!(c.rows[2].seconds_per_game, 300.0);
        assert_eq!(c.rows[3].per_game_display, "0:00");
        assert_eq!(c.rows[3].share, Some(0.0));
        assert!(c.notes[2].contains("not exclusively 5v5"));
    }
    #[test]
    fn incoherent_inputs_reject_instead_of_guessing() {
        let mut i = input();
        i.games = 0;
        assert!(build(i).is_err());
        let mut i = input();
        i.total += 1;
        assert!(build(i).is_err());
        let mut i = input();
        i.goalie_starts = Some(1);
        assert!(build(i).is_err());
    }
    #[test]
    fn goalie_starts_and_zero_total_are_separate() {
        let mut i = input();
        i.skater_strengths = None;
        i.goalie_starts = Some(1);
        i.total = 0;
        let c = build(i).unwrap();
        assert_eq!(c.rows.len(), 1);
        assert_eq!(c.starts, Some(1));
        assert_eq!(c.rows[0].share, None);
        let mut i = input();
        i.skater_strengths = None;
        i.goalie_starts = Some(3);
        assert!(build(i).is_err());
    }
}
