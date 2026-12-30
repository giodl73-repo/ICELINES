//! Goal selectors and evidence reads shared by the NHL adapter and web surface.

use std::{future::Future, pin::Pin};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalTarget {
    pub game_id: u64,
    pub event_id: u32,
}
impl GoalTarget {
    pub fn new(game_id: u64, event_id: u32) -> Result<Self> {
        anyhow::ensure!(
            (2_000_000_000..=2_099_999_999).contains(&game_id) && event_id > 0,
            "Use a ten-digit NHL game ID and a positive event ID"
        );
        Ok(Self { game_id, event_id })
    }
    pub fn parse(input: &str) -> Result<Self> {
        let value = input.trim();
        let parts: Vec<String> = if value.starts_with("https://") {
            let u = url::Url::parse(value)?;
            anyhow::ensure!(
                u.username().is_empty()
                    && u.password().is_none()
                    && u.port_or_known_default() == Some(443),
                "Use an official NHL goal link"
            );
            let p: Vec<_> = u
                .path_segments()
                .context("Goal URL has no path")?
                .filter(|s| !s.is_empty())
                .collect();
            match u.host_str(){
    Some("www.nhl.com"|"nhl.com") if p.len()==4&&p[0]=="ppt-replay"&&p[1]=="goal"=>vec![p[2].into(),p[3].into()],
    Some("wsr.nhle.com") if p.len()==4&&p[0]=="sprites"=>{
     let event=p[3].strip_prefix("ev").and_then(|s|s.strip_suffix(".json")).context("Invalid NHL tracking event URL")?;
     let season=p[2].get(..4).and_then(|s|s.parse::<u32>().ok()).context("Invalid NHL game ID")?;
     anyhow::ensure!(p[1]==format!("{season}{}",season+1),"Tracking URL season does not match game");vec![p[2].into(),event.into()]
    },
    _=>bail!("Paste an NHL Goal Visualizer link or GAME_ID/EVENT_ID; video and game-page links do not identify one goal")
   }
        } else {
            value.split('/').map(str::to_owned).collect()
        };
        anyhow::ensure!(
            parts.len() == 2,
            "Use GAME_ID/EVENT_ID or an NHL Goal Visualizer URL"
        );
        Self::new(
            parts[0].parse().context("Invalid game ID")?,
            parts[1].parse().context("Invalid event ID")?,
        )
    }
    pub fn key(self) -> String {
        format!("{}/{}", self.game_id, self.event_id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GoalVisualizerAssist {
    pub player_id: Option<u32>,
    pub name: Option<String>,
    pub sweater_number: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GoalVisualizerGoal {
    pub event_id: u32,
    pub period: u8,
    pub period_type: String,
    pub time_in_period: String,
    pub situation_code: Option<String>,
    pub strength: Option<String>,
    pub scorer_id: Option<u32>,
    pub scorer_name: Option<String>,
    pub team_abbrev: Option<String>,
    pub shot_type: Option<String>,
    pub home_team_defending_side: Option<String>,
    pub assists: Vec<GoalVisualizerAssist>,
    pub replay_url: Option<String>,
}

pub type GoalAnalysisResponse<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

pub trait GoalAnalysisProvider: Send + Sync {
    fn prepare(&self, target: GoalTarget) -> GoalAnalysisResponse<'_, Value>;
    fn discover(&self, game: u64) -> GoalAnalysisResponse<'_, Vec<GoalVisualizerGoal>>;
}
