pub use icelines_source_contract::schedule::{parse_game, parse_game_week, ScheduledGame};

#[cfg(test)]
mod tests {
    use super::{parse_game, parse_game_week};
    use serde_json::json;

    #[test]
    fn reads_current_series_status_shape() {
        let raw = json!({
            "id": 2025030104_u64,
            "gameType": 3,
            "awayTeam": {"abbrev": "NYR", "score": 3},
            "homeTeam": {"abbrev": "WSH", "score": 2},
            "gameState": "FINAL",
            "seriesStatus": {
                "gameNumberOfSeries": 4,
                "topSeedTeamAbbrev": "WSH",
                "topSeedWins": 1,
                "bottomSeedTeamAbbrev": "NYR",
                "bottomSeedWins": 3
            }
        });

        let game = parse_game(&raw, Some("2026-04-29")).expect("valid game");
        assert_eq!(game.series_game.as_deref(), Some("Game 4"));
        assert_eq!(game.away_wins, Some(3));
        assert_eq!(game.home_wins, Some(1));
        assert!(game.is_final());
        assert_eq!(game.series_label().as_deref(), Some("NYR 3–1 WSH · Game 4"));
    }

    #[test]
    fn rejects_missing_game_id() {
        assert!(parse_game(&json!({"gameType": 2}), None).is_none());
    }

    fn week() -> serde_json::Value {
        json!({"gameWeek": [{"date": "2026-04-29", "games": [{
            "id": 2025030104_u64, "gameType": 3,
            "startTimeUTC": "2026-04-29T23:00:00Z", "gameState": "FUT",
            "awayTeam": {"abbrev": "NYR"}, "homeTeam": {"abbrev": "WSH"}
        }]}]})
    }

    #[test]
    fn game_week_preserves_unknown_scores_and_explicit_empty_days() {
        let games = parse_game_week(&week()).unwrap();
        assert_eq!(games[0].date, "2026-04-29");
        assert_eq!(games[0].away_score, None);
        assert!(!games[0].is_final());
        assert!(
            parse_game_week(&json!({"gameWeek": [{"date": "2026-04-30", "games": []}]}))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn browser_week_golden_preserves_zero_unavailable_and_series_context() {
        let raw = serde_json::from_str(include_str!(
            "../../tests/fixtures/browser-schedule-week.json"
        ))
        .unwrap();
        let games = parse_game_week(&raw).unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].game_id, 2025030104);
        assert_eq!(games[0].home_score, Some(0));
        assert_eq!(
            games[0].series_label().as_deref(),
            Some("NYR 3–1 WSH · Game 4")
        );
        assert_eq!(games[1].away_score, None);
    }

    #[test]
    fn game_week_rejects_partial_schema_duplicate_identity_and_wrapped_scores() {
        for bad in [
            json!({}),
            json!({"gameWeek": []}),
            json!({"gameWeek": [{"date": "2026-02-30", "games": []}]}),
            json!({"gameWeek": [{"date": "2026-04-29"}]}),
        ] {
            assert!(parse_game_week(&bad).is_err());
        }
        for score in [json!(256), json!(-1), json!("3")] {
            let mut raw = week();
            raw["gameWeek"][0]["games"][0]["awayTeam"]["score"] = score;
            assert!(parse_game_week(&raw).is_err());
        }
        let mut raw = week();
        let game = raw["gameWeek"][0]["games"][0].clone();
        raw["gameWeek"][0]["games"]
            .as_array_mut()
            .unwrap()
            .push(game);
        assert!(parse_game_week(&raw).is_err());
        let mut raw = week();
        raw["gameWeek"][0]["games"][0]["gameDate"] = json!("2026-04-30");
        assert!(parse_game_week(&raw).is_err());
    }
}
