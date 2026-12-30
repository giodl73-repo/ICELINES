//! Player facts borrowed from their independent owners.

use icelines_domain_kit::teams::{Position, TeamAbbr};

use crate::season::Season;

use crate::{
    identity::PlayerIdentity,
    player_contract::PlayerContract,
    season_read::SeasonStatsRead,
    season_stats::{SeasonStats, SeasonType},
};

/// Additive query view that does not require an assembled `SeasonStats`.
///
/// Identity/contract references retain their original ownership and historical
/// context. As with `PlayerView`, callers supply a coherent player/window. Provider
/// lookups use identity.id; position, goalie applicability and teams use season
/// facts. Contract facts are carried unchanged; the current evaluator has no
/// contract predicates. Creating this view does not allocate or clone any data.
pub struct PlayerRead<'a, R: SeasonStatsRead + ?Sized = SeasonStats> {
    pub identity: &'a PlayerIdentity,
    pub stats: &'a R,
    pub contract: Option<&'a PlayerContract>,
}

impl<R: SeasonStatsRead + ?Sized> PlayerRead<'_, R> {
    pub fn position(&self) -> Position {
        self.stats.position()
    }
    pub fn is_goalie(&self) -> bool {
        self.stats.goalie().is_some()
    }
    /// Same last-stint semantics as the existing PlayerView.
    pub fn team(&self) -> Option<&TeamAbbr> {
        self.stats.team_stints().last().map(|s| &s.team)
    }
}

/// Supplies a borrowed player without prescribing repository storage.
pub trait PlayerReadSource {
    type Stats: SeasonStatsRead + ?Sized;

    fn player_read(&self) -> PlayerRead<'_, Self::Stats>;
}

impl<R: SeasonStatsRead + ?Sized> PlayerReadSource for PlayerRead<'_, R> {
    type Stats = R;

    fn player_read(&self) -> PlayerRead<'_, R> {
        PlayerRead {
            identity: self.identity,
            stats: self.stats,
            contract: self.contract,
        }
    }
}

impl<P: PlayerReadSource + ?Sized> PlayerReadSource for &P {
    type Stats = P::Stats;

    fn player_read(&self) -> PlayerRead<'_, Self::Stats> {
        (**self).player_read()
    }
}

/// Read-only access to skaters in a season window.
pub trait SkaterRepository {
    fn has_window(&self, season: Season, season_type: SeasonType) -> bool;
    fn skaters(
        &self,
        season: Season,
        season_type: SeasonType,
    ) -> impl Iterator<Item = impl PlayerReadSource> + '_;
}
