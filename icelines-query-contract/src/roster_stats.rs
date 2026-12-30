//! Write boundary for normalized identity, statistics, and current rosters.

use icelines_domain_kit::{identity::PlayerId, teams::TeamAbbr};
use thiserror::Error;

use crate::career_history::CareerStatsSink;
use crate::identity::IdentityMergeError;
use crate::player_contract::PlayerContract;
use crate::season::Season;
use crate::season_stats::SeasonType;

#[derive(Debug, Error, PartialEq)]
#[non_exhaustive]
pub enum RepoError {
    #[error("identity merge failed: {0}")]
    IdentityMerge(#[from] IdentityMergeError),
    #[error(
        "stats upserted before identity for player {id} at \
         {season}/{season_type}"
    )]
    StatsWithoutIdentity {
        id: PlayerId,
        season: Season,
        season_type: SeasonType,
    },
}

/// Destination for a normalized season load, including separate roster authority.
pub trait RosterStatsSink: CareerStatsSink {
    fn write_contract(&mut self, id: PlayerId, contract: PlayerContract);

    fn write_current_roster(
        &mut self,
        team: TeamAbbr,
        season: Season,
        season_type: SeasonType,
        player_ids: impl IntoIterator<Item = PlayerId>,
    );
}
