//! Team scoring over inclusive NHL game dates, across season boundaries.
use chrono::NaiveDate;
use std::collections::BTreeMap;

pub use icelines_source_contract::date_range::GameScoring;
use icelines_source_contract::date_range::{validate_scoring_rows, validate_scoring_window};

pub use icelines_query_contract::date_range_report::{
    parse_sort_chain, select_scoring_rows, valid_scoring_sort, ScoringFilter, ScoringRow, SortTerm,
    SCORING_COLUMNS,
};

/// Reject incomplete/duplicated or incorrectly scoped source records rather than
/// displaying plausible but wrong counts. EV is the official evPoints field.
pub fn scoring_rows(
    games: &[GameScoring],
    team: &str,
    from: NaiveDate,
    to: NaiveDate,
    game_type: u8,
    sort: &str,
) -> Result<Vec<ScoringRow>, String> {
    validate_scoring_window(from, to, game_type)?;
    if !valid_scoring_sort(sort) {
        return Err("sort must be a date-range table column key".into());
    }
    validate_scoring_rows(games, team, from, to, game_type)?;
    let mut rows = BTreeMap::<u32, ScoringRow>::new();
    for g in games {
        let r = rows.entry(g.player_id).or_insert_with(|| ScoringRow {
            player_id: g.player_id,
            name: g.skater_full_name.clone(),
            position: g.position_code.clone(),
            games: 0,
            goals: 0,
            assists: 0,
            points: 0,
            ev_points: 0,
            pp_points: 0,
            sh_points: 0,
            points_per_game: 0.0,
            ev_points_per_game: 0.0,
            points_rank: 0,
            ev_points_rank: 0,
        });
        r.games += 1;
        r.goals += g.goals;
        r.assists += g.assists;
        r.points += g.points;
        r.ev_points += g.ev_points;
        r.pp_points += g.pp_points;
        r.sh_points += g.sh_points;
    }
    select_scoring_rows(
        rows.into_values().collect(),
        &ScoringFilter {
            sort: sort.into(),
            ..Default::default()
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    fn game(id: u64, date: &str, player: u32, ev: u32, pp: u32) -> GameScoring {
        GameScoring {
            player_id: player,
            skater_full_name: format!("Skater {player}"),
            position_code: "C".into(),
            team_abbrev: "BOS".into(),
            game_id: id,
            game_date: date.parse().unwrap(),
            games_played: 1,
            goals: ev + pp,
            assists: 0,
            points: ev + pp,
            ev_points: ev,
            pp_points: pp,
            sh_points: 0,
        }
    }
    fn run(games: &[GameScoring], sort: &str) -> Result<Vec<ScoringRow>, String> {
        scoring_rows(
            games,
            "BOS",
            "2026-02-28".parse().unwrap(),
            "2026-11-11".parse().unwrap(),
            2,
            sort,
        )
    }
    #[test]
    fn date_range_cross_season_boundaries_ev_and_tied_ranks() {
        let games = [
            game(2025020001, "2026-02-28", 1, 1, 0),
            game(2026020001, "2026-11-11", 1, 0, 2),
            game(2026020001, "2026-11-11", 2, 2, 1),
        ];
        let rows = run(&games, "ev-points").unwrap();
        assert_eq!(rows[0].player_id, 2);
        assert_eq!(rows[1].games, 2);
        assert_eq!(rows[0].points_rank, 1);
        assert_eq!(rows[1].points_rank, 1);
        assert_eq!(rows[1].ev_points_rank, 2);
    }
    #[test]
    fn date_range_filters_rosters_positions_rates_and_recomputes_ranks() {
        let mut games = vec![
            game(2025020001, "2026-02-28", 1, 1, 0),
            game(2026020001, "2026-11-11", 1, 0, 2),
            game(2026020001, "2026-11-11", 2, 2, 1),
            game(2026020001, "2026-11-11", 3, 10, 0),
            game(2026020001, "2026-11-11", 4, 0, 0),
        ];
        games[0].position_code = "L".into();
        games[1].position_code = "L".into();
        games[2].position_code = "RW".into();
        games[3].position_code = "D".into();
        let rows = run(&games, "ppg").unwrap();
        assert_eq!(rows[0].player_id, 3);
        let roster = BTreeSet::from([1, 3]);
        let mut filter = ScoringFilter {
            then_by: String::new(),
            position: "F".into(),
            roster_scope: "all".into(),
            sort: "ev-ppg".into(),
            order: "desc".into(),
        };
        let forwards = select_scoring_rows(rows.clone(), &filter, None).unwrap();
        assert_eq!(forwards.len(), 3);
        assert_eq!(forwards[0].player_id, 2);
        assert_eq!(forwards[1].points_per_game, 1.5);
        assert_eq!(forwards[1].ev_points_per_game, 0.5);
        assert_eq!(forwards[0].points_rank, 1);
        assert_eq!(forwards[1].points_rank, 1);
        filter.roster_scope = "current".into();
        assert!(select_scoring_rows(rows.clone(), &filter, None).is_err());
        let current = select_scoring_rows(rows.clone(), &filter, Some(&roster)).unwrap();
        assert_eq!(current.len(), 1);
        assert_eq!(current[0].games, 2);
        assert_eq!(current[0].points, 3);
        assert_eq!(current[0].ev_points_rank, 1);
        filter.roster_scope = "former".into();
        let former = select_scoring_rows(rows.clone(), &filter, Some(&roster)).unwrap();
        assert_eq!(
            former.iter().map(|r| r.player_id).collect::<Vec<_>>(),
            vec![2, 4]
        );
        filter.position = "LW".into();
        filter.roster_scope = "all".into();
        assert_eq!(
            select_scoring_rows(rows, &filter, None).unwrap()[0].player_id,
            1
        );
    }
    #[test]
    fn date_range_sort_direction_changes_order_without_changing_stats_or_ranks() {
        let games = [
            game(2025020001, "2026-02-28", 1, 1, 0),
            game(2026020001, "2026-11-11", 1, 1, 1),
            game(2026020001, "2026-11-11", 2, 2, 0),
        ];
        let rows = run(&games, "points").unwrap();
        let mut filter = ScoringFilter {
            sort: "ppg".into(),
            ..Default::default()
        };
        let desc = select_scoring_rows(rows.clone(), &filter, None).unwrap();
        assert_eq!(
            desc.iter().map(|r| r.player_id).collect::<Vec<_>>(),
            vec![2, 1]
        );
        assert_eq!(desc[1].points_per_game, 1.5);
        assert_eq!(desc[1].points, 3);
        assert_eq!(desc[1].points_rank, 1);
        filter.order = "asc".into();
        let asc = select_scoring_rows(rows.clone(), &filter, None).unwrap();
        assert_eq!(
            asc.iter().map(|r| r.player_id).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert_eq!(asc[0].ev_points_per_game, 1.0);
        assert_eq!(asc[0].points_rank, 1);
        filter.sort = "goals".into();
        filter.order = "desc".into();
        assert_eq!(
            select_scoring_rows(rows.clone(), &filter, None).unwrap()[0].goals,
            3
        );
        filter.sort = "name".into();
        filter.order = "asc".into();
        assert_eq!(
            select_scoring_rows(rows, &filter, None).unwrap()[0].name,
            "Skater 1"
        );
        filter.order = "sideways".into();
        assert!(filter.validate().is_err());
    }
    #[test]
    fn date_range_secondary_rates_precede_implicit_tiebreaks_and_reject_duplicate_keys() {
        let games = [
            game(2025020001, "2026-02-28", 1, 1, 2),
            game(2025020001, "2026-02-28", 2, 2, 1),
            game(2025020001, "2026-02-28", 3, 3, 0),
        ];
        let rows = run(&games, "ppg").unwrap();
        let mut filter = ScoringFilter {
            sort: "ppg".into(),
            then_by: "ev-ppg:desc".into(),
            ..Default::default()
        };
        let result = select_scoring_rows(rows.clone(), &filter, None).unwrap();
        assert_eq!(
            result.iter().map(|r| r.player_id).collect::<Vec<_>>(),
            vec![3, 2, 1]
        );
        assert!(result
            .iter()
            .all(|r| r.points_per_game == 3.0 && r.points_rank == 1));
        filter.then_by = "ev-ppg:asc,name:desc".into();
        assert_eq!(
            select_scoring_rows(rows, &filter, None).unwrap()[0].player_id,
            1
        );
        filter.then_by = "ppg:asc".into();
        assert!(filter.validate().is_err());
        filter.then_by = "ev-ppg:desc,ev-ppg:asc".into();
        assert!(filter.validate().is_err());
        filter.then_by = "ev-ppg:sideways".into();
        assert!(filter.validate().is_err());
    }
    #[test]
    fn date_range_rejects_duplicates_wrong_team_dates_type_and_missing_strength() {
        let g = game(2025020001, "2026-02-28", 1, 1, 0);
        assert!(run(&[g.clone(), g.clone()], "points").is_err());
        let mut bad = g.clone();
        bad.team_abbrev = "SEA".into();
        assert!(run(&[bad], "points").is_err());
        let mut bad = g.clone();
        bad.game_date = "2026-02-27".parse().unwrap();
        assert!(run(&[bad], "points").is_err());
        let mut bad = g.clone();
        bad.game_id = 2025030001;
        assert!(run(&[bad], "points").is_err());
        let mut bad = g;
        bad.ev_points = 0;
        assert!(run(&[bad], "points").is_err());
    }
}
