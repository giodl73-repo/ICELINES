//! Calendar data consumed by schedule, scores, and playoff views.

use std::{future::Future, pin::Pin};

use crate::{
    playoff_bracket::PlayoffBracket, schedule::ScheduledGame, standings::TeamStandingInput,
};

pub type CalendarResponse<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

pub trait CalendarProvider: Send + Sync {
    fn today_schedule(&self) -> CalendarResponse<'_, Vec<ScheduledGame>>;
    fn date_schedule<'a>(&'a self, date: &'a str) -> CalendarResponse<'a, Vec<ScheduledGame>>;
    fn team_schedule<'a>(
        &'a self,
        team: &'a str,
        season: &'a str,
    ) -> CalendarResponse<'a, Vec<ScheduledGame>>;
    fn standings(&self) -> CalendarResponse<'_, Vec<TeamStandingInput>>;
    fn bundled_playoffs(&self, season: &str) -> Option<PlayoffBracket>;
    fn live_playoffs(&self, year: u16) -> CalendarResponse<'_, PlayoffBracket>;
}
