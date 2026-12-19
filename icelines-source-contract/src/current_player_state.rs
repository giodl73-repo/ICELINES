//! Replay inputs and reconciled player state shared by prospect consumers.

use chrono::{DateTime, Utc};
use icelines_domain_kit::identity::PlayerId;
use serde::{Deserialize, Serialize};

use crate::source_facts::{
    ClubRef, FactAssertion, FactId, IdentityReviewDecision, OrganizationId,
    PlayerParticipationFact, ProviderIdentityProposal, SourceContractError, SourceDisclosure,
    SourceExclusion, SourceFact, StagedPlayerAssertion,
};

pub const CURRENT_PLAYER_STATE_POLICY_VERSION: &str = "current-player-state.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityReplayMode {
    AsKnown,
    ReconstructedIdentity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayCutoffs {
    pub effective_cutoff: DateTime<Utc>,
    pub knowledge_cutoff: DateTime<Utc>,
    pub identity_mode: IdentityReplayMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RightsStatus {
    Supported,
    Expired,
    Transferred,
    Unknown,
    Conflicted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RightsResolution {
    pub status: RightsStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization: Option<OrganizationId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transferred_from: Option<OrganizationId>,
    pub fact_ids: Vec<FactId>,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssignmentStatus {
    Assigned,
    Unknown,
    Conflicted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssignmentResolution {
    pub status: AssignmentStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub club: Option<ClubRef>,
    pub fact_ids: Vec<FactId>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParticipationObservation {
    pub fact_id: FactId,
    pub occurred_at: DateTime<Utc>,
    pub fact: PlayerParticipationFact,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerCurrentState {
    pub policy_version: String,
    pub player_id: PlayerId,
    pub effective_cutoff: DateTime<Utc>,
    pub knowledge_cutoff: DateTime<Utc>,
    pub input_fact_ids: Vec<FactId>,
    pub rights: RightsResolution,
    pub assignment: AssignmentResolution,
    pub participation_only: Vec<ParticipationObservation>,
    pub disclosures: Vec<SourceDisclosure>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReviewedPublicationLowering {
    pub assertions: Vec<FactAssertion<SourceFact>>,
    pub exclusions: Vec<SourceExclusion>,
    pub disclosures: Vec<SourceDisclosure>,
}

/// Replay policy supplied by the source implementation.
pub trait PlayerStateReplay {
    fn policy_version(&self) -> &'static str;

    fn reconcile(
        &self,
        proposals: &[ProviderIdentityProposal],
        staged: &[StagedPlayerAssertion],
        decisions: &[IdentityReviewDecision],
        cutoffs: ReplayCutoffs,
    ) -> Result<ReviewedPublicationLowering, SourceContractError>;

    fn resolve(
        &self,
        player_id: PlayerId,
        facts: &[FactAssertion<SourceFact>],
        cutoffs: ReplayCutoffs,
    ) -> PlayerCurrentState;
}
