#[cfg(test)]
use icelines_query_contract::workbench::WORKBENCH_CATALOG;
use icelines_query_contract::workbench::{
    WorkbenchExperience, WorkbenchId, WorkbenchPaneBinding, WorkbenchSurface, WorkbenchZone,
    WORKBENCH_EXPERIENCES, WORKBENCH_PANE_BINDINGS,
};

use crate::tui::app::Screen;

pub fn screen_for_workbench(id: WorkbenchId) -> Option<Screen> {
    match id {
        WorkbenchId::League => Some(Screen::Home),
        WorkbenchId::Stats => Some(Screen::Queries),
        WorkbenchId::Goalies => Some(Screen::Goalies),
        WorkbenchId::Depth => Some(Screen::Depth),
        WorkbenchId::Scores => Some(Screen::Tonight),
        WorkbenchId::Schedule => Some(Screen::Schedule),
        WorkbenchId::Transactions => Some(Screen::Transactions),
        WorkbenchId::Playoffs => Some(Screen::Playoffs),
        WorkbenchId::Favorites => Some(Screen::Favorites),
        WorkbenchId::Groups => Some(Screen::Groups),
        WorkbenchId::Fantasy => Some(Screen::FantasyToday),
        WorkbenchId::Simulate => Some(Screen::FantasySim),
        WorkbenchId::Poach => Some(Screen::Poach),
        WorkbenchId::Docs => Some(Screen::Help),
        WorkbenchId::Admin => Some(Screen::Fetch),
        WorkbenchId::Team
        | WorkbenchId::Player
        | WorkbenchId::Game
        | WorkbenchId::Watchlist
        | WorkbenchId::Reports
        | WorkbenchId::Records
        | WorkbenchId::Career => None,
    }
}

#[cfg(test)]
pub fn no_arg_workbench_screens() -> impl Iterator<Item = (WorkbenchId, Screen)> {
    WORKBENCH_CATALOG
        .iter()
        .filter_map(|entry| screen_for_workbench(entry.id).map(|screen| (entry.id, screen)))
}

pub fn workbench_for_screen(screen: &Screen) -> Option<WorkbenchId> {
    match screen {
        Screen::Home => Some(WorkbenchId::League),
        Screen::Queries | Screen::Projections | Screen::Search => Some(WorkbenchId::Stats),
        Screen::Goalies | Screen::GoalieDetailById(_) => Some(WorkbenchId::Goalies),
        Screen::Depth | Screen::DepthTeam(_) => Some(WorkbenchId::Depth),
        Screen::Team(_) => Some(WorkbenchId::Team),
        Screen::TeamCard { .. } => Some(WorkbenchId::Simulate),
        Screen::PlayerById(_) => Some(WorkbenchId::Player),
        Screen::Tonight => Some(WorkbenchId::Scores),
        Screen::Schedule | Screen::ScheduleTeam(_) | Screen::ScheduleMatchup(_, _) => {
            Some(WorkbenchId::Schedule)
        }
        Screen::Transactions => Some(WorkbenchId::Transactions),
        Screen::Playoffs | Screen::SeriesDetail(_) => Some(WorkbenchId::Playoffs),
        Screen::GameDetail(_) => Some(WorkbenchId::Game),
        Screen::Favorites => Some(WorkbenchId::Favorites),
        Screen::Groups | Screen::GroupDetail(_) => Some(WorkbenchId::Groups),
        Screen::FantasyToday | Screen::FantasyGaps => Some(WorkbenchId::Fantasy),
        Screen::FantasySim => Some(WorkbenchId::Simulate),
        Screen::Poach => Some(WorkbenchId::Poach),
        Screen::Help => Some(WorkbenchId::Docs),
        Screen::Fetch => Some(WorkbenchId::Admin),
        Screen::PlayerRecordsById(_) => Some(WorkbenchId::Records),
        Screen::PlayerAwardsById(_) | Screen::PlayerStreaksById(_) | Screen::CompsById(_) => {
            Some(WorkbenchId::Player)
        }
    }
}

pub fn tui_pane_bindings_for_zone(
    zone: WorkbenchZone,
) -> impl Iterator<Item = &'static WorkbenchPaneBinding> {
    WORKBENCH_PANE_BINDINGS.iter().filter(move |binding| {
        binding.zone == zone && binding.supported_surfaces.contains(&WorkbenchSurface::Tui)
    })
}

pub fn tui_bound_experiences() -> impl Iterator<Item = &'static WorkbenchExperience> {
    WORKBENCH_EXPERIENCES.iter().filter(|experience| {
        experience
            .supported_surfaces
            .contains(&WorkbenchSurface::Tui)
            && screen_for_workbench(experience.center).is_some()
    })
}

pub fn tui_experience_for_workbench(id: WorkbenchId) -> Option<&'static WorkbenchExperience> {
    tui_bound_experiences().find(|experience| experience.center == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use icelines_query_contract::workbench::{WorkbenchExperienceId, WorkbenchPaneBindingId};

    #[test]
    fn l0_tui_workbench_adapter_covers_main_no_arg_screens() {
        let mapped: Vec<_> = no_arg_workbench_screens()
            .map(|(_id, screen)| screen)
            .collect();

        for screen in [
            Screen::Home,
            Screen::Queries,
            Screen::Goalies,
            Screen::Depth,
            Screen::Tonight,
            Screen::Schedule,
            Screen::Transactions,
            Screen::Playoffs,
            Screen::Favorites,
            Screen::Groups,
            Screen::Poach,
            Screen::FantasyToday,
            Screen::FantasySim,
            Screen::Help,
            Screen::Fetch,
        ] {
            assert!(mapped.contains(&screen), "missing TUI screen {screen:?}");
        }
    }

    #[test]
    fn l0_tui_workbench_adapter_defers_argument_targets() {
        for id in [
            WorkbenchId::Team,
            WorkbenchId::Player,
            WorkbenchId::Game,
            WorkbenchId::Records,
            WorkbenchId::Career,
        ] {
            assert!(
                screen_for_workbench(id).is_none(),
                "{id:?} requires an argument and must not lower to a fake screen"
            );
        }
    }

    #[test]
    fn l0_tui_workbench_adapter_maps_active_screen_to_catalog_id() {
        assert_eq!(
            workbench_for_screen(&Screen::Home),
            Some(WorkbenchId::League)
        );
        assert_eq!(
            workbench_for_screen(&Screen::Queries),
            Some(WorkbenchId::Stats)
        );
        assert_eq!(
            workbench_for_screen(&Screen::Tonight),
            Some(WorkbenchId::Scores)
        );
        assert_eq!(
            workbench_for_screen(&Screen::FantasySim),
            Some(WorkbenchId::Simulate)
        );
    }

    #[test]
    fn l0_tui_workbench_adapter_exposes_tui_safe_pane_bindings() {
        let left: Vec<_> = tui_pane_bindings_for_zone(WorkbenchZone::LeftPane)
            .map(|binding| binding.id)
            .collect();
        let right: Vec<_> = tui_pane_bindings_for_zone(WorkbenchZone::RightPane)
            .map(|binding| binding.id)
            .collect();

        assert_eq!(
            left,
            vec![
                WorkbenchPaneBindingId::FavoritesLeft,
                WorkbenchPaneBindingId::WatchlistLeft,
                WorkbenchPaneBindingId::GroupsLeft,
                WorkbenchPaneBindingId::SavedQueriesLeft,
                WorkbenchPaneBindingId::RecentEntitiesLeft,
                WorkbenchPaneBindingId::FantasyRosterLeft
            ]
        );
        assert_eq!(
            right,
            vec![
                WorkbenchPaneBindingId::ScheduleRight,
                WorkbenchPaneBindingId::PlayerRight,
                WorkbenchPaneBindingId::TeamRight,
                WorkbenchPaneBindingId::StatFilterRight,
                WorkbenchPaneBindingId::GoalieRight,
                WorkbenchPaneBindingId::GameRight,
                WorkbenchPaneBindingId::ScoringTrendRight,
                WorkbenchPaneBindingId::OutlookSummaryRight,
                WorkbenchPaneBindingId::PoachFiltersRight,
                WorkbenchPaneBindingId::FantasySimulationRight,
                WorkbenchPaneBindingId::RecordsRight,
                WorkbenchPaneBindingId::CareerRight,
                WorkbenchPaneBindingId::DataSourceRight,
                WorkbenchPaneBindingId::DocsHelpRight
            ]
        );
    }

    #[test]
    fn l0_tui_workbench_adapter_exposes_supported_experiences_with_screens() {
        let experiences: Vec<_> = tui_bound_experiences()
            .map(|experience| experience.id)
            .collect();

        assert_eq!(
            experiences,
            vec![
                WorkbenchExperienceId::TonightBench,
                WorkbenchExperienceId::ScoringRoom,
                WorkbenchExperienceId::TeamRoom,
                WorkbenchExperienceId::FantasyRoom,
                WorkbenchExperienceId::AdminRoom,
            ]
        );
    }

    #[test]
    fn l0_tui_workbench_adapter_finds_experience_by_center() {
        assert_eq!(
            tui_experience_for_workbench(WorkbenchId::Stats).map(|experience| experience.id),
            Some(WorkbenchExperienceId::ScoringRoom)
        );
        assert_eq!(
            tui_experience_for_workbench(WorkbenchId::Depth).map(|experience| experience.id),
            Some(WorkbenchExperienceId::TeamRoom)
        );
        assert!(tui_experience_for_workbench(WorkbenchId::Goalies).is_none());
    }
}
