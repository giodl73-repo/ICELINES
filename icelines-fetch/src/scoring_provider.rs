use std::path::Path;

use anyhow::Result;
use icelines_domain_kit::gamecenter_scoring::ScoringEventInput;
use icelines_domain_kit::identity::GameId;
use icelines_domain_kit::season::Season;
use icelines_domain_kit::season_stats::SeasonType;
use icelines_query_contract::scoring_outlook::{
    TeamScoringOutlookSourceStatus, TeamScoringOutlookView,
};
use icelines_query_contract::scoring_projection::{
    GameScoringReportView, HighStickingSummary, NaturalHatTrick, NaturalHatTrickSummary,
    PlayerScoringProfileView, RegulationGoalSequence, RegulationWinningGoalSummary,
    ScoringEventSummary, TeamScoringProfileView, ThreeShotHatTrick, ThreeShotHatTrickSummary,
    TonightFavoritePlayerScoringRow, TonightFavoriteTeamScoringRow, TonightScoringIntelView,
};
use icelines_query_contract::view_context::ViewContext;

use icelines_query_contract::scoring::{ScoringRead, ScoringReader};

use crate::datastore::DataStore;
use crate::manifest::{DataKey, DataKind};
use crate::nhl_api::{parse_boxscore, parse_play_by_play};
use icelines_source_contract::gamecenter::boxscore_has_skater_scoring;

pub struct LocalScoringReader;

impl ScoringReader for LocalScoringReader {
    type Game = GameScoringReportView;
    type Team = TeamScoringProfileView;
    type Player = PlayerScoringProfileView;
    type TeamOutlook = TeamScoringOutlookView;
    type ScheduleStatus = TeamScoringOutlookSourceStatus;
    type Tonight = TonightScoringIntelView;

    fn game(&self, root: &Path, context: ViewContext, game_id: u64) -> ScoringRead<Self::Game> {
        read_installed(root, |store| {
            load_game_scoring_report(store, context, game_id)
        })
    }

    fn team(&self, root: &Path, context: ViewContext, team: &str) -> ScoringRead<Self::Team> {
        read_installed(root, |store| {
            load_team_scoring_profile(store, context, team)
        })
    }

    fn player(
        &self,
        root: &Path,
        context: ViewContext,
        id: u32,
        name: String,
    ) -> ScoringRead<Self::Player> {
        read_installed(root, |store| {
            load_player_scoring_profile(store, context, id, name)
        })
    }

    fn team_outlook(
        &self,
        root: &Path,
        context: ViewContext,
        team: &str,
    ) -> ScoringRead<Self::TeamOutlook> {
        read_installed(root, |store| {
            crate::scoring_outlook_provider::load_team_scoring_outlook(store, context, team)
        })
    }

    fn schedule_remaining(
        &self,
        root: &Path,
        season: Season,
        team: &str,
    ) -> ScoringRead<(Option<u32>, Self::ScheduleStatus)> {
        read_installed(root, |store| {
            crate::scoring_outlook_provider::schedule_remaining_for_team(store, season, team)
        })
    }

    fn tonight(
        &self,
        root: &Path,
        context: ViewContext,
        date: &str,
        teams: &[String],
        players: &[(String, Option<u32>)],
    ) -> ScoringRead<Self::Tonight> {
        read_installed(root, |store| {
            load_tonight_scoring_intel(store, context, date, teams, players)
        })
    }
}

fn read_installed<T>(root: &Path, read: impl FnOnce(&DataStore) -> T) -> ScoringRead<T> {
    if !root.join("manifest").is_dir() {
        return Ok(None);
    }
    let store = DataStore::open(root).map_err(|err| err.to_string())?;
    Ok(Some(read(&store)))
}

pub fn load_scoring_event_inputs(store: &DataStore) -> Result<Vec<ScoringEventInput>> {
    let mut out = Vec::new();
    for entry in store.manifest().list(DataKind::PlayByPlay) {
        let DataKey::Game(game_id) = entry.key else {
            continue;
        };
        let date = entry
            .path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(str::to_owned);
        let Some(raw) = store.load_play_by_play_raw(DataKey::Game(game_id)) else {
            continue;
        };
        let parsed = parse_play_by_play(&raw, game_id.0);
        for mut event in parsed.scoring_events {
            event.date = event.date.or_else(|| date.clone());
            out.push(event);
        }
    }

    out.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then(a.game_id.cmp(&b.game_id))
            .then(a.period.cmp(&b.period))
            .then(a.event_id.cmp(&b.event_id))
    });
    Ok(out)
}

pub fn load_game_scoring_report(
    store: &DataStore,
    context: ViewContext,
    game_id: u64,
) -> GameScoringReportView {
    let key = DataKey::Game(GameId(game_id));
    let date = store
        .manifest()
        .get(DataKind::PlayByPlay, &key)
        .and_then(|entry| {
            entry
                .path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(str::to_owned)
        });
    let Some(raw) = store.load_play_by_play_raw(key) else {
        return GameScoringReportView::from_source_events(context, game_id, false, Vec::new());
    };

    let parsed = parse_play_by_play(&raw, game_id);
    let mut events = parsed.scoring_events;
    for event in &mut events {
        event.date = event.date.take().or_else(|| date.clone());
    }
    GameScoringReportView::from_source_events(context, game_id, true, events)
}

pub fn load_team_scoring_profile(
    store: &DataStore,
    context: ViewContext,
    team: &str,
) -> TeamScoringProfileView {
    let team = team.to_ascii_uppercase();
    let mut source_loaded = false;
    let mut events = Vec::new();
    for entry in store.manifest().list(DataKind::PlayByPlay) {
        let DataKey::Game(game_id) = entry.key else {
            continue;
        };
        if !game_matches_window(
            game_id.0,
            context.window.season.0,
            context.window.season_type,
        ) {
            continue;
        }
        let date = entry
            .path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(str::to_owned);
        let Some(raw) = store.load_play_by_play_raw(DataKey::Game(game_id)) else {
            continue;
        };
        let parsed = parse_play_by_play(&raw, game_id.0);
        if parsed.away_abbrev.eq_ignore_ascii_case(&team)
            || parsed.home_abbrev.eq_ignore_ascii_case(&team)
        {
            source_loaded = true;
        }
        for mut event in parsed.scoring_events.into_iter().filter(|event| {
            event
                .event_owner_team_abbrev
                .as_deref()
                .is_some_and(|event_team| event_team.eq_ignore_ascii_case(&team))
        }) {
            event.date = event.date.take().or_else(|| date.clone());
            events.push(event);
        }
    }
    events.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then(a.game_id.cmp(&b.game_id))
            .then(a.period.cmp(&b.period))
            .then(a.event_id.cmp(&b.event_id))
    });
    TeamScoringProfileView::from_source_events(context, team, source_loaded, events)
}

pub fn load_player_scoring_profile(
    store: &DataStore,
    context: ViewContext,
    player_id: u32,
    player_name: impl Into<String>,
) -> PlayerScoringProfileView {
    let mut source_loaded = false;
    let mut events = Vec::new();
    for event in load_scoring_event_inputs(store).unwrap_or_default() {
        source_loaded = true;
        if event.shooting_player_id == Some(player_id) || event.scoring_player_id == Some(player_id)
        {
            events.push(event);
        }
    }
    events.sort_by(|a, b| {
        a.date
            .cmp(&b.date)
            .then(a.game_id.cmp(&b.game_id))
            .then(a.period.cmp(&b.period))
            .then(a.event_id.cmp(&b.event_id))
    });
    PlayerScoringProfileView::from_source_events(
        context,
        player_id,
        player_name,
        source_loaded,
        events,
    )
}

pub fn load_tonight_scoring_intel(
    store: &DataStore,
    context: ViewContext,
    date: &str,
    favorite_teams: &[String],
    favorite_players: &[(String, Option<u32>)],
) -> TonightScoringIntelView {
    let mut source_loaded = false;
    let mut games_loaded = 0usize;
    let mut natural_hat_tricks = NaturalHatTrickSummary {
        completed_games: 0,
        matches: Vec::new(),
    };
    let mut regulation_winners = RegulationWinningGoalSummary {
        completed_games: 0,
        goals_by_period: [0; 3],
    };
    let mut high_sticking = HighStickingSummary {
        calls: 0,
        completed_games: 0,
    };
    let mut events = Vec::new();
    for entry in store.manifest().list(DataKind::PlayByPlay) {
        let entry_date = entry
            .path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str());
        if entry_date != Some(date) {
            continue;
        }
        let DataKey::Game(game_id) = entry.key else {
            continue;
        };
        let Some(raw) = store.load_play_by_play_raw(DataKey::Game(game_id)) else {
            continue;
        };
        source_loaded = true;
        games_loaded += 1;
        let parsed = parse_play_by_play(&raw, game_id.0);
        if parsed.game_id == game_id.0 && parsed.game_date.as_deref() == Some(date) {
            if let Some(sequence) = parsed.regulation_final_score.and_then(|score| {
                RegulationGoalSequence::from_events(&parsed.scoring_events, score)
            }) {
                if let Some(period) = sequence.winning_goal_period() {
                    regulation_winners.completed_games += 1;
                    regulation_winners.goals_by_period[usize::from(period) - 1] += 1;
                }
                if let Some(matches) = sequence.single_period_natural_hat_tricks() {
                    natural_hat_tricks.completed_games += 1;
                    natural_hat_tricks
                        .matches
                        .extend(matches.into_iter().filter_map(|goal| {
                            let player_id = goal.scoring_player_id?;
                            Some(NaturalHatTrick {
                                game_id: goal.game_id,
                                player_id,
                                player_name: cached_roster_name(&raw, player_id)
                                    .unwrap_or_else(|| format!("Player {player_id}")),
                                team: goal.event_owner_team_abbrev.clone().unwrap_or_default(),
                                period: goal.period,
                            })
                        }));
                }
            }
            if let Some(calls) = parsed.high_sticking_calls {
                high_sticking.calls += calls;
                high_sticking.completed_games += 1;
            }
        }
        events.extend(parsed.scoring_events.into_iter().map(|mut event| {
            event.date = event.date.take().or_else(|| Some(date.to_string()));
            event
        }));
    }
    events.sort_by(|a, b| {
        a.game_id
            .cmp(&b.game_id)
            .then(a.period.cmp(&b.period))
            .then(a.event_id.cmp(&b.event_id))
    });

    let team_rows = favorite_teams
        .iter()
        .map(|team| {
            let team_events: Vec<_> = events
                .iter()
                .filter(|event| {
                    event
                        .event_owner_team_abbrev
                        .as_deref()
                        .is_some_and(|event_team| event_team.eq_ignore_ascii_case(team))
                })
                .cloned()
                .collect();
            TonightFavoriteTeamScoringRow {
                team: team.to_ascii_uppercase(),
                events_loaded: team_events.len(),
                summary: ScoringEventSummary::from_events(&team_events),
            }
        })
        .collect();

    let player_rows = favorite_players
        .iter()
        .map(|(key, player_id)| {
            let player_events: Vec<_> = events
                .iter()
                .filter(|event| {
                    player_id.is_some_and(|pid| {
                        event.shooting_player_id == Some(pid)
                            || event.scoring_player_id == Some(pid)
                    })
                })
                .cloned()
                .collect();
            TonightFavoritePlayerScoringRow {
                player_key: key.clone(),
                player_id: *player_id,
                events_loaded: player_events.len(),
                summary: ScoringEventSummary::from_events(&player_events),
            }
        })
        .collect();

    let mut view = TonightScoringIntelView::from_favorites(
        context,
        date.to_string(),
        games_loaded,
        source_loaded,
        &events,
        team_rows,
        player_rows,
    );
    view.high_sticking = (high_sticking.completed_games > 0).then_some(high_sticking);
    view.three_shot_hat_tricks = load_three_shot_hat_tricks(store, date);
    natural_hat_tricks
        .matches
        .sort_by_key(|row| (row.game_id, row.period, row.player_id));
    view.natural_hat_tricks =
        (natural_hat_tricks.completed_games > 0).then_some(natural_hat_tricks);
    view.regulation_winners =
        (regulation_winners.completed_games > 0).then_some(regulation_winners);
    view
}

fn cached_roster_name(raw: &serde_json::Value, player_id: u32) -> Option<String> {
    let player = raw["rosterSpots"]
        .as_array()?
        .iter()
        .find(|row| row["playerId"].as_u64() == Some(u64::from(player_id)))?;
    let first = player["firstName"]["default"].as_str()?;
    let last = player["lastName"]["default"].as_str()?;
    Some(format!("{first} {last}"))
}

fn load_three_shot_hat_tricks(store: &DataStore, date: &str) -> Option<ThreeShotHatTrickSummary> {
    let mut summary = ThreeShotHatTrickSummary {
        completed_boxscores: 0,
        matches: Vec::new(),
    };
    for entry in store.manifest().list(DataKind::Boxscore) {
        if entry
            .path
            .parent()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            != Some(date)
        {
            continue;
        }
        let DataKey::Game(game_id) = entry.key else {
            continue;
        };
        let Some(raw) = store.load_boxscore_raw(DataKey::Game(game_id)) else {
            continue;
        };
        if raw["id"].as_u64() != Some(game_id.0)
            || raw["gameDate"].as_str() != Some(date)
            || !boxscore_has_skater_scoring(&raw)
        {
            continue;
        }
        let boxscore = parse_boxscore(&raw, game_id.0);
        summary.completed_boxscores += 1;
        summary.matches.extend(
            boxscore
                .away_skaters
                .into_iter()
                .chain(boxscore.home_skaters)
                .filter(|row| row.goals == 3 && row.sog == 3)
                .map(|row| ThreeShotHatTrick {
                    game_id: game_id.0,
                    player_id: row.player_id,
                    player_name: row.player_name,
                    team: row.team_abbrev,
                }),
        );
    }
    summary
        .matches
        .sort_by_key(|row| (row.game_id, row.player_id));
    (summary.completed_boxscores > 0).then_some(summary)
}

fn game_matches_window(game_id: u64, season: u32, season_type: SeasonType) -> bool {
    let start_year = season / 10_000;
    let game_start_year = (game_id / 1_000_000) as u32;
    let game_type = ((game_id / 10_000) % 100) as u8;
    game_start_year == start_year
        && matches!(
            (season_type, game_type),
            (SeasonType::Regular, 2) | (SeasonType::Playoff, 3)
        )
}

#[cfg(test)]
mod tests {
    use std::fs;

    use chrono::Utc;
    use icelines_core::freshness::{FetchSource, Freshness, Ttl};
    use icelines_core::{Completeness, SourceKind, ViewWindow};
    use icelines_domain_kit::gamecenter_scoring::ShotEventKind;
    use icelines_domain_kit::season::Season;
    use icelines_domain_kit::season_stats::SeasonType;
    use serde_json::json;

    use super::*;
    use crate::manifest::ManifestEntry;

    #[test]
    fn l1_scoring_provider_reads_manifest_backed_play_by_play() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path().join("data");
        let play_path = root
            .join("play_by_play")
            .join("2025-10-07")
            .join("2025020001.json");
        fs::create_dir_all(play_path.parent().expect("parent")).expect("mkdir");
        fs::write(
            &play_path,
            serde_json::to_vec(&json!({
                "id": 2025020001u64,
                "awayTeam": {"id": 16, "abbrev": "CHI"},
                "homeTeam": {"id": 24, "abbrev": "LAK"},
                "plays": [
                    {
                        "eventId": 21,
                        "periodDescriptor": {"number": 1, "periodType": "REG"},
                        "timeInPeriod": "03:10",
                        "typeDescKey": "shot-on-goal",
                        "details": {
                            "eventOwnerTeamId": 16,
                            "shootingPlayerId": 8483493,
                            "goalieInNetId": 8475683,
                            "xCoord": 66,
                            "yCoord": -1,
                            "zoneCode": "O",
                            "shotType": "snap"
                        }
                    }
                ]
            }))
            .expect("serialize"),
        )
        .expect("write play-by-play");

        let store = DataStore::open(&root).expect("open store");
        store
            .manifest()
            .upsert(
                DataKind::PlayByPlay,
                ManifestEntry {
                    key: DataKey::Game(GameId(2025020001)),
                    path: play_path,
                    freshness: Freshness {
                        fetched_at: Utc::now(),
                        source: FetchSource::Manual,
                        ttl: Ttl::Static,
                    },
                },
            )
            .expect("upsert manifest");

        let events = load_scoring_event_inputs(&store).expect("load events");

        assert_eq!(events.len(), 1);
        assert_eq!(events[0].game_id, 2025020001);
        assert_eq!(events[0].date.as_deref(), Some("2025-10-07"));
        assert_eq!(events[0].kind, ShotEventKind::ShotOnGoal);
        assert_eq!(events[0].event_owner_team_abbrev.as_deref(), Some("CHI"));
        assert_eq!(events[0].location.x_coord, Some(66));
    }

    #[test]
    fn l1_game_scoring_report_marks_missing_play_by_play_source() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path().join("data");
        let store = DataStore::open(&root).expect("open store");
        let context = ViewContext::new(ViewWindow::new(Season(20252026), SeasonType::Regular));

        let report = load_game_scoring_report(&store, context, 2025020001);

        assert!(report.events.is_empty());
        assert_eq!(
            report.context.source_state[0].source,
            SourceKind::PlayByPlay
        );
        assert_eq!(
            report.context.source_state[0].state,
            Completeness::Unavailable
        );
    }

    #[test]
    fn l1_game_scoring_report_marks_loaded_zero_event_play_by_play_complete() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path().join("data");
        let play_path = root
            .join("play_by_play")
            .join("2025-10-07")
            .join("2025020002.json");
        fs::create_dir_all(play_path.parent().expect("parent")).expect("mkdir");
        fs::write(
            &play_path,
            serde_json::to_vec(&json!({
                "id": 2025020002u64,
                "gameDate": "2025-10-07",
                "awayTeam": {"id": 16, "abbrev": "CHI"},
                "homeTeam": {"id": 24, "abbrev": "LAK"},
                "plays": [
                    {
                        "eventId": 12,
                        "periodDescriptor": {"number": 1, "periodType": "REG"},
                        "timeInPeriod": "04:00",
                        "typeDescKey": "penalty",
                        "details": {
                            "eventOwnerTeamId": 16,
                            "typeCode": "MIN",
                            "duration": 2
                        }
                    }
                ]
            }))
            .expect("serialize"),
        )
        .expect("write play-by-play");

        let store = DataStore::open(&root).expect("open store");
        store
            .manifest()
            .upsert(
                DataKind::PlayByPlay,
                ManifestEntry {
                    key: DataKey::Game(GameId(2025020002)),
                    path: play_path,
                    freshness: Freshness {
                        fetched_at: Utc::now(),
                        source: FetchSource::Manual,
                        ttl: Ttl::Static,
                    },
                },
            )
            .expect("upsert manifest");
        let context = ViewContext::new(ViewWindow::new(Season(20252026), SeasonType::Regular));

        let report = load_game_scoring_report(&store, context, 2025020002);

        assert!(report.events.is_empty());
        assert_eq!(report.summary.shot_attempts, 0);
        assert_eq!(
            report.context.source_state[0].source,
            SourceKind::PlayByPlay
        );
        assert_eq!(report.context.source_state[0].state, Completeness::Complete);
    }

    #[test]
    fn l1_team_scoring_profile_filters_team_and_window() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path().join("data");
        let play_path = root
            .join("play_by_play")
            .join("2025-10-07")
            .join("2025020001.json");
        fs::create_dir_all(play_path.parent().expect("parent")).expect("mkdir");
        fs::write(
            &play_path,
            serde_json::to_vec(&json!({
                "id": 2025020001u64,
                "gameDate": "2025-10-07",
                "awayTeam": {"id": 16, "abbrev": "CHI"},
                "homeTeam": {"id": 24, "abbrev": "LAK"},
                "plays": [
                    {
                        "eventId": 21,
                        "periodDescriptor": {"number": 1, "periodType": "REG"},
                        "timeInPeriod": "03:10",
                        "typeDescKey": "shot-on-goal",
                        "details": {
                            "eventOwnerTeamId": 16,
                            "shootingPlayerId": 8483493,
                            "xCoord": 66,
                            "yCoord": -1
                        }
                    },
                    {
                        "eventId": 22,
                        "periodDescriptor": {"number": 1, "periodType": "REG"},
                        "timeInPeriod": "03:20",
                        "typeDescKey": "shot-on-goal",
                        "details": {
                            "eventOwnerTeamId": 24,
                            "shootingPlayerId": 8471685,
                            "xCoord": -66,
                            "yCoord": 1
                        }
                    }
                ]
            }))
            .expect("serialize"),
        )
        .expect("write play-by-play");

        let store = DataStore::open(&root).expect("open store");
        store
            .manifest()
            .upsert(
                DataKind::PlayByPlay,
                ManifestEntry {
                    key: DataKey::Game(GameId(2025020001)),
                    path: play_path,
                    freshness: Freshness {
                        fetched_at: Utc::now(),
                        source: FetchSource::Manual,
                        ttl: Ttl::Static,
                    },
                },
            )
            .expect("upsert manifest");
        let context = ViewContext::new(ViewWindow::new(Season(20252026), SeasonType::Regular));

        let view = load_team_scoring_profile(&store, context, "CHI");

        assert_eq!(view.team, "CHI");
        assert_eq!(view.events.len(), 1);
        assert_eq!(view.summary.shots_on_goal, 1);
        assert_eq!(view.context.source_state[0].state, Completeness::Complete);
    }

    #[test]
    fn l1_tonight_scoring_intel_filters_favorites_by_date() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path().join("data");
        let play_path = root
            .join("play_by_play")
            .join("2025-10-07")
            .join("2025020001.json");
        fs::create_dir_all(play_path.parent().expect("parent")).expect("mkdir");
        fs::write(
            &play_path,
            serde_json::to_vec(&json!({
                "id": 2025020001u64,
                "gameDate": "2025-10-07",
                "awayTeam": {"id": 16, "abbrev": "CHI"},
                "homeTeam": {"id": 24, "abbrev": "LAK"},
                "plays": [{
                    "eventId": 21,
                    "periodDescriptor": {"number": 1, "periodType": "REG"},
                    "timeInPeriod": "03:10",
                    "typeDescKey": "goal",
                    "details": {
                        "eventOwnerTeamId": 16,
                        "scoringPlayerId": 8483493,
                        "xCoord": 66,
                        "yCoord": -1
                    }
                }]
            }))
            .expect("serialize"),
        )
        .expect("write play-by-play");
        let store = DataStore::open(&root).expect("open store");
        store
            .manifest()
            .upsert(
                DataKind::PlayByPlay,
                ManifestEntry {
                    key: DataKey::Game(GameId(2025020001)),
                    path: play_path,
                    freshness: Freshness {
                        fetched_at: Utc::now(),
                        source: FetchSource::Manual,
                        ttl: Ttl::Static,
                    },
                },
            )
            .expect("upsert manifest");
        let context = ViewContext::new(ViewWindow::new(Season(20252026), SeasonType::Regular));

        let view = load_tonight_scoring_intel(
            &store,
            context,
            "2025-10-07",
            &["CHI".to_string()],
            &[("8483493".to_string(), Some(8483493))],
        );

        assert_eq!(view.games_loaded, 1);
        assert_eq!(view.summary.goals, 1);
        assert_eq!(view.favorite_teams[0].summary.goals, 1);
        assert_eq!(view.favorite_players[0].summary.goals, 1);
        assert_eq!(view.context.source_state[0].state, Completeness::Complete);
    }

    #[test]
    fn l1_player_scoring_profile_filters_player_events() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path().join("data");
        let play_path = root
            .join("play_by_play")
            .join("2025-10-07")
            .join("2025020001.json");
        fs::create_dir_all(play_path.parent().expect("parent")).expect("mkdir");
        fs::write(
            &play_path,
            serde_json::to_vec(&json!({
                "id": 2025020001u64,
                "gameDate": "2025-10-07",
                "awayTeam": {"id": 16, "abbrev": "CHI"},
                "homeTeam": {"id": 24, "abbrev": "LAK"},
                "plays": [
                    {
                        "eventId": 21,
                        "periodDescriptor": {"number": 1, "periodType": "REG"},
                        "timeInPeriod": "03:10",
                        "typeDescKey": "goal",
                        "details": {
                            "eventOwnerTeamId": 16,
                            "scoringPlayerId": 8483493,
                            "xCoord": 66,
                            "yCoord": -1
                        }
                    },
                    {
                        "eventId": 22,
                        "periodDescriptor": {"number": 1, "periodType": "REG"},
                        "timeInPeriod": "04:10",
                        "typeDescKey": "shot-on-goal",
                        "details": {
                            "eventOwnerTeamId": 24,
                            "shootingPlayerId": 8471685,
                            "xCoord": -66,
                            "yCoord": 1
                        }
                    }
                ]
            }))
            .expect("serialize"),
        )
        .expect("write play-by-play");
        let store = DataStore::open(&root).expect("open store");
        store
            .manifest()
            .upsert(
                DataKind::PlayByPlay,
                ManifestEntry {
                    key: DataKey::Game(GameId(2025020001)),
                    path: play_path,
                    freshness: Freshness {
                        fetched_at: Utc::now(),
                        source: FetchSource::Manual,
                        ttl: Ttl::Static,
                    },
                },
            )
            .expect("upsert manifest");
        let context = ViewContext::new(ViewWindow::new(Season(20252026), SeasonType::Regular));

        let view = load_player_scoring_profile(&store, context, 8483493, "Connor Bedard");

        assert_eq!(view.player_id, 8483493);
        assert_eq!(view.summary.goals, 1);
        assert_eq!(view.summary.shots_on_goal, 1);
        assert_eq!(view.events.len(), 1);
        assert_eq!(view.context.source_state[0].state, Completeness::Complete);
    }
}
