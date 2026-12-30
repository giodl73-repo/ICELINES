//! Canonical NHL live-source adapter selection.

use icelines_source_contract::prospect_live::ProspectLiveAdapters;

use crate::nhl::draft_picks::OfficialNhlDraftPicksAdapter;
use crate::nhl::player_landing::OfficialNhlDraftAdapter;
use crate::nhl::roster::OfficialNhlRosterAdapter;
use crate::nhl::trade_tracker::NhlTradeTrackerAdapter;

pub fn canonical_prospect_live_adapters() -> ProspectLiveAdapters {
    ProspectLiveAdapters {
        draft: |year, captured| Ok(Box::new(OfficialNhlDraftPicksAdapter::new(year, captured)?)),
        roster: |team, captured| Ok(Box::new(OfficialNhlRosterAdapter::new(team, captured)?)),
        landing: |player, captured| {
            Ok(Box::new(
                OfficialNhlDraftAdapter::new(player, captured)
                    .map_err(|error| error.to_string())?,
            ))
        },
        trade: |year, captured, url, organizations| {
            Ok(Box::new(NhlTradeTrackerAdapter::new(
                year,
                captured,
                url,
                organizations,
            )?))
        },
    }
}
