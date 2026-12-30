//! Watch rules, watchlist membership, and imported roster reads for Poach.

use chrono::{DateTime, Utc};
use icelines_domain_kit::{identity::PlayerId, teams::TeamAbbr};
use serde::{Deserialize, Serialize};

use crate::mutation::MutationResultView;
use crate::view_context::{SourceKind, ViewContext};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum DeploymentSignal {
    Actual {
        source: SourceKind,
        fetched_at: Option<DateTime<Utc>>,
        label: String,
    },
    Estimated {
        proxy: String,
        generated_at: Option<DateTime<Utc>>,
    },
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AvailabilityState {
    Available,
    RosteredByUser,
    Watched,
    ImportedRostered,
    ImportedAvailable,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatchRule {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub trigger: WatchRuleTrigger,
    pub last_fired: Option<DateTime<Utc>>,
    pub unsupported_sources: Vec<SourceKind>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchRuleMutationOperation {
    Create,
    Enable,
    Disable,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchRuleMutationIntent {
    pub operation: WatchRuleMutationOperation,
    pub rule_id: String,
    pub enabled: bool,
}

impl WatchRuleMutationIntent {
    pub fn resolve(rule_id: &str, enabled: bool) -> Result<Self, String> {
        let rule_id = rule_id.trim();
        if rule_id.is_empty() {
            return Err("watch rule id is required".to_string());
        }
        Ok(Self {
            operation: if enabled {
                WatchRuleMutationOperation::Enable
            } else {
                WatchRuleMutationOperation::Disable
            },
            rule_id: rule_id.to_string(),
            enabled,
        })
    }

    pub fn create(rule_id: &str) -> Result<Self, String> {
        let rule_id = rule_id.trim();
        if rule_id.is_empty() {
            return Err("watch rule id is required".to_string());
        }
        Ok(Self {
            operation: WatchRuleMutationOperation::Create,
            rule_id: rule_id.to_string(),
            enabled: true,
        })
    }

    pub fn delete(rule_id: &str) -> Result<Self, String> {
        let rule_id = rule_id.trim();
        if rule_id.is_empty() {
            return Err("watch rule id is required".to_string());
        }
        Ok(Self {
            operation: WatchRuleMutationOperation::Delete,
            rule_id: rule_id.to_string(),
            enabled: false,
        })
    }

    pub fn result_view(&self, context: ViewContext, changed: bool) -> MutationResultView {
        let operation = match self.operation {
            WatchRuleMutationOperation::Create => "create",
            WatchRuleMutationOperation::Enable => "enable",
            WatchRuleMutationOperation::Disable => "disable",
            WatchRuleMutationOperation::Delete => "delete",
        };
        let message = if changed {
            format!("{operation} watch rule '{}'", self.rule_id)
        } else {
            format!("No watch rule change needed for '{}'", self.rule_id)
        };
        if changed {
            MutationResultView::applied(context, operation, self.rule_id.clone(), message, None)
        } else {
            MutationResultView::noop(context, operation, self.rule_id.clone(), message, None)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum WatchRuleTrigger {
    PlayerPromoted {
        player_id: Option<PlayerId>,
        evidence: DeploymentSignal,
    },
    CategoryThreshold {
        category: String,
        threshold: f64,
    },
    GoalieBackToBackStart {
        team: Option<TeamAbbr>,
    },
    AvailabilityChanged {
        player_id: Option<PlayerId>,
        state: AvailabilityState,
    },
}

pub struct FantasyRosterKeys {
    pub all_rostered: Vec<String>,
    pub user_rostered: Vec<String>,
}

pub trait PoachStore<Rule = WatchRule>: Send + Sync {
    fn watch_rules(&self) -> Vec<Rule>;
    fn watchlist_player_keys(&self) -> Vec<String>;
    fn set_watch_rule_enabled(&self, id: &str, enabled: bool) -> Result<bool, String>;
    fn delete_watch_rule(&self, id: &str) -> Result<bool, String>;
    fn save_watch_rule(&self, rule: &Rule) -> Result<(), String>;
    fn fantasy_roster_keys(&self, league_name: Option<&str>) -> Option<FantasyRosterKeys>;
}
