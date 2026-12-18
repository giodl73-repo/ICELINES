//! NHL landing adapter for the player awards query.

use icelines_query_contract::{
    player_awards::{PlayerAwardsProvider, PlayerAwardsResponse},
    view_context::ViewContext,
};

use crate::nhl_api::NhlApiClient;

pub struct NhlPlayerAwards;

impl PlayerAwardsProvider for NhlPlayerAwards {
    fn player_awards<'a>(
        &'a self,
        player_id: u32,
        player_name: &'a str,
        context: ViewContext,
    ) -> PlayerAwardsResponse<'a> {
        Box::pin(async move {
            NhlApiClient::production()
                .fetch_player_awards(player_id, player_name, context)
                .await
                .map_err(|err| err.to_string())
        })
    }
}
