//! Requests, results, and service boundary for explicit game-cache loading.

use std::{future::Future, path::Path, pin::Pin};

use icelines_domain_kit::{season::Season, season_stats::SeasonType};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GameCacheArtifact {
    Boxscore,
    PlayByPlay,
}

impl GameCacheArtifact {
    pub fn parse_list(value: &str) -> Result<Vec<Self>, String> {
        let mut out = Vec::new();
        for raw in value.split(',') {
            let token = raw.trim().to_ascii_lowercase();
            let artifact = match token.as_str() {
                "" => continue,
                "boxscore" | "boxscores" | "game-lines" => Self::Boxscore,
                "play-by-play" | "play_by_play" | "pbp" | "scoring" | "scoring-events"
                | "shot-events" | "shots" => Self::PlayByPlay,
                other => {
                    return Err(format!(
                        "unknown game-cache artifact '{other}' - valid: boxscore, play-by-play, scoring-events"
                    ));
                }
            };
            if !out.contains(&artifact) {
                out.push(artifact);
            }
        }
        if out.is_empty() {
            return Err("at least one game-cache artifact is required".to_string());
        }
        Ok(out)
    }
}

#[derive(Debug, Clone)]
pub struct GameCacheLoadRequest {
    pub season: Season,
    pub season_type: SeasonType,
    pub teams: Vec<String>,
    pub artifacts: Vec<GameCacheArtifact>,
}

#[derive(Debug, Clone)]
pub struct FavoriteGameCacheLoadRequest {
    pub season: Season,
    pub season_type: SeasonType,
    pub player_ids: Vec<u32>,
    pub teams: Vec<String>,
    pub artifacts: Vec<GameCacheArtifact>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameCacheLoadSummary {
    pub season: u32,
    pub season_type: String,
    pub teams: Vec<String>,
    pub scheduled_games: usize,
    pub final_games: usize,
    pub cached_artifacts: usize,
    pub fetched_artifacts: usize,
    pub failed_artifacts: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoriteGameCacheLoadSummary {
    pub season: u32,
    pub season_type: String,
    pub player_count: usize,
    pub team_count: usize,
    pub cache_requests: usize,
    pub scheduled_games: usize,
    pub final_games: usize,
    pub cached_artifacts: usize,
    pub fetched_artifacts: usize,
    pub failed_artifacts: usize,
    pub errors: Vec<String>,
}

pub type GameCacheResponse<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

pub trait GameCacheLoader: Send + Sync {
    fn load_team<'a>(
        &'a self,
        data_root: &'a Path,
        request: GameCacheLoadRequest,
    ) -> GameCacheResponse<'a, GameCacheLoadSummary>;

    fn load_favorites<'a>(
        &'a self,
        data_root: &'a Path,
        request: FavoriteGameCacheLoadRequest,
    ) -> GameCacheResponse<'a, FavoriteGameCacheLoadSummary>;
}
