//! NHL adapter for game detail inputs.

use icelines_source_contract::game_boxscore::{
    BoxscoreResponse, GameBoxscoreInput, GameBoxscoreProvider, GameGoalInput, GameGoalieInput,
    GameSkaterInput,
};

use crate::nhl_api::{Boxscore, NhlApiClient, SkaterLine};

pub struct NhlGameBoxscores;

impl GameBoxscoreProvider for NhlGameBoxscores {
    fn fetch_boxscore(&self, game_id: u64) -> BoxscoreResponse<'_> {
        Box::pin(async move {
            NhlApiClient::production()
                .fetch_boxscore(game_id)
                .await
                .map(game_boxscore_input)
                .map_err(|error| error.to_string())
        })
    }
}

pub fn game_boxscore_input(boxscore: Boxscore) -> GameBoxscoreInput {
    GameBoxscoreInput {
        game_id: boxscore.game_id,
        away_abbrev: boxscore.away_abbrev,
        home_abbrev: boxscore.home_abbrev,
        away_score: boxscore.away_score,
        home_score: boxscore.home_score,
        game_state: boxscore.game_state,
        last_period: boxscore.last_period,
        goals: boxscore
            .goals
            .into_iter()
            .map(|goal| GameGoalInput {
                period: goal.period,
                period_type: goal.period_type,
                time_in_period: goal.time_in_period,
                scorer_team: goal.scorer_team,
                scorer_name: goal.scorer_name,
                assist1_name: goal.assist1_name,
                assist2_name: goal.assist2_name,
                away_score: goal.away_score,
                home_score: goal.home_score,
            })
            .collect(),
        goalies: boxscore
            .goalies
            .into_iter()
            .map(|goalie| GameGoalieInput {
                player_id: goalie.player_id,
                player_name: goalie.player_name,
                team_abbrev: goalie.team_abbrev,
                saves: goalie.saves,
                shots: goalie.shots,
                decision: goalie.decision,
            })
            .collect(),
        away_skaters: boxscore
            .away_skaters
            .into_iter()
            .map(skater_input)
            .collect(),
        home_skaters: boxscore
            .home_skaters
            .into_iter()
            .map(skater_input)
            .collect(),
    }
}

fn skater_input(skater: SkaterLine) -> GameSkaterInput {
    GameSkaterInput {
        player_id: skater.player_id,
        player_name: skater.player_name,
        position: skater.position,
        toi_seconds: skater.toi_seconds,
        sog: skater.sog,
        hits: skater.hits,
        blocked_shots: skater.blocked_shots,
        takeaways: skater.takeaways,
        giveaways: skater.giveaways,
        goals: skater.goals,
        assists: skater.assists,
        plus_minus: skater.plus_minus,
    }
}
