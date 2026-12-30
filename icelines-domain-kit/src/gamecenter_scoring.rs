//! Play-by-play scoring observations and their portable interpretation.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShotEventKind {
    Goal,
    ShotOnGoal,
    MissedShot,
    BlockedShot,
}

impl ShotEventKind {
    pub fn counts_as_goal(self) -> bool {
        matches!(self, Self::Goal)
    }

    pub fn counts_as_shot_on_goal(self) -> bool {
        matches!(self, Self::Goal | Self::ShotOnGoal)
    }

    pub fn counts_as_unblocked_attempt(self) -> bool {
        matches!(self, Self::Goal | Self::ShotOnGoal | Self::MissedShot)
    }

    pub fn counts_as_attempt(self) -> bool {
        matches!(
            self,
            Self::Goal | Self::ShotOnGoal | Self::MissedShot | Self::BlockedShot
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShotLocation {
    pub x_coord: Option<i16>,
    pub y_coord: Option<i16>,
    pub zone_code: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InsideShotBucket {
    Crease,
    Inside,
    Slot,
    Outside,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct InsideShotProxy {
    pub bucket: InsideShotBucket,
    pub distance_ft: Option<f64>,
}

impl InsideShotProxy {
    pub fn from_location(location: &ShotLocation) -> Self {
        let Some(x_coord) = location.x_coord else {
            return Self::unknown();
        };
        let Some(y_coord) = location.y_coord else {
            return Self::unknown();
        };

        let x_distance = 89.0 - f64::from(x_coord).abs();
        let y_distance = f64::from(y_coord);
        let distance_ft = (x_distance.powi(2) + y_distance.powi(2)).sqrt();
        Self {
            bucket: InsideShotBucket::from_distance_ft(distance_ft),
            distance_ft: Some(distance_ft),
        }
    }

    fn unknown() -> Self {
        Self {
            bucket: InsideShotBucket::Unknown,
            distance_ft: None,
        }
    }
}

impl InsideShotBucket {
    pub fn from_distance_ft(distance_ft: f64) -> Self {
        if distance_ft <= 10.0 {
            Self::Crease
        } else if distance_ft <= 25.0 {
            Self::Inside
        } else if distance_ft <= 40.0 {
            Self::Slot
        } else {
            Self::Outside
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Crease => "crease",
            Self::Inside => "inside",
            Self::Slot => "slot",
            Self::Outside => "outside",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoringEventInput {
    pub game_id: u64,
    pub event_id: u32,
    pub date: Option<String>,
    pub kind: ShotEventKind,
    pub period: u8,
    pub period_type: String,
    pub time_in_period: String,
    pub situation_code: Option<String>,
    pub event_owner_team_id: Option<u32>,
    pub event_owner_team_abbrev: Option<String>,
    pub event_owner_side: Option<TeamSide>,
    pub shooting_player_id: Option<u32>,
    pub scoring_player_id: Option<u32>,
    pub blocking_player_id: Option<u32>,
    pub goalie_in_net_id: Option<u32>,
    pub location: ShotLocation,
    pub shot_type: Option<String>,
    pub reason: Option<String>,
    pub home_team_defending_side: Option<String>,
    pub away_score: Option<u8>,
    pub home_score: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TeamSide {
    Away,
    Home,
}

impl ScoringEventInput {
    pub fn inside_shot_proxy(&self) -> InsideShotProxy {
        InsideShotProxy::from_location(&self.location)
    }

    pub fn scoring_attempt_player_id(&self) -> Option<u32> {
        match self.kind {
            ShotEventKind::Goal => self.scoring_player_id,
            ShotEventKind::ShotOnGoal | ShotEventKind::MissedShot | ShotEventKind::BlockedShot => {
                self.shooting_player_id
            }
        }
    }

    pub fn matches_scoring_attempt_player(&self, player_id: u32) -> bool {
        self.scoring_attempt_player_id() == Some(player_id)
    }

    pub fn skater_state(&self) -> Option<String> {
        self.situation_counts()
            .map(|(away_skaters, home_skaters)| format!("{away_skaters}v{home_skaters}"))
    }

    pub fn owner_strength_state(&self) -> Option<StrengthState> {
        if self.period_type == "SO" {
            return None;
        }
        situation_strength(self.situation_code.as_deref()?, self.event_owner_side?)
    }

    fn situation_counts(&self) -> Option<(u32, u32)> {
        situation_counts(self.situation_code.as_deref()?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StrengthState {
    EvenStrength,
    PowerPlay,
    PenaltyKill,
    EmptyNet,
}

pub fn situation_counts(code: &str) -> Option<(u32, u32)> {
    let mut chars = code.chars();
    let away_goalie = chars.next()?;
    let away_skaters = chars.next()?.to_digit(10)?;
    let home_skaters = chars.next()?.to_digit(10)?;
    let home_goalie = chars.next()?;
    if !matches!(away_goalie, '0' | '1')
        || !matches!(home_goalie, '0' | '1')
        || chars.next().is_some()
    {
        return None;
    }
    Some((away_skaters, home_skaters))
}

pub fn situation_strength(code: &str, side: TeamSide) -> Option<StrengthState> {
    let (away_skaters, home_skaters) = situation_counts(code)?;
    // A missing goalie changes skater counts without establishing a penalty state.
    if code.starts_with('0') || code.ends_with('0') {
        return Some(StrengthState::EmptyNet);
    }
    match side {
        TeamSide::Away => strength_state_name(away_skaters, home_skaters),
        TeamSide::Home => strength_state_name(home_skaters, away_skaters),
    }
}

pub fn strength_state_name(owner_skaters: u32, opponent_skaters: u32) -> Option<StrengthState> {
    match owner_skaters.cmp(&opponent_skaters) {
        std::cmp::Ordering::Greater => Some(StrengthState::PowerPlay),
        std::cmp::Ordering::Equal => Some(StrengthState::EvenStrength),
        std::cmp::Ordering::Less => Some(StrengthState::PenaltyKill),
    }
}
