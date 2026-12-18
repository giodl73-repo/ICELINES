//! NHL calendar adapter for the shared source contract.

use icelines_source_contract::{
    calendar::{CalendarProvider, CalendarResponse},
    playoff_bracket::PlayoffBracket,
    schedule::ScheduledGame,
    standings::TeamStandingInput,
};

use crate::{bundled, nhl_api::NhlApiClient};

pub struct NhlCalendar {
    client: NhlApiClient,
}

impl Default for NhlCalendar {
    fn default() -> Self {
        Self {
            client: NhlApiClient::production(),
        }
    }
}

impl CalendarProvider for NhlCalendar {
    fn today_schedule(&self) -> CalendarResponse<'_, Vec<ScheduledGame>> {
        Box::pin(async {
            self.client
                .fetch_today_schedule()
                .await
                .map_err(|err| err.to_string())
        })
    }

    fn date_schedule<'a>(&'a self, date: &'a str) -> CalendarResponse<'a, Vec<ScheduledGame>> {
        Box::pin(async {
            self.client
                .fetch_schedule_for_date(date)
                .await
                .map_err(|err| err.to_string())
        })
    }

    fn team_schedule<'a>(
        &'a self,
        team: &'a str,
        season: &'a str,
    ) -> CalendarResponse<'a, Vec<ScheduledGame>> {
        Box::pin(async {
            self.client
                .fetch_team_season_schedule(team, season)
                .await
                .map_err(|err| err.to_string())
        })
    }

    fn standings(&self) -> CalendarResponse<'_, Vec<TeamStandingInput>> {
        Box::pin(async {
            self.client
                .fetch_standings_now()
                .await
                .map(|rows| {
                    rows.iter()
                        .map(|row| row.to_team_standing_input())
                        .collect()
                })
                .map_err(|err| err.to_string())
        })
    }

    fn bundled_playoffs(&self, season: &str) -> Option<PlayoffBracket> {
        bundled::load_playoffs(season).map(|bundle| bundle.to_bracket())
    }

    fn live_playoffs(&self, year: u16) -> CalendarResponse<'_, PlayoffBracket> {
        Box::pin(async move {
            self.client
                .fetch_playoff_bracket(year)
                .await
                .map_err(|err| err.to_string())
        })
    }
}
