//! What the application does once the apps worker's lists were taken. The
//! apps are looked up again first, so whatever shows them next, Settings
//! with what the quick ring can hold among them, finds the new ones.

// -- Crate Imports --
use super::super::AppState;
use super::super::icon_trace::{Milestone, milestone};
use crate::app::windows::app_lookup::AppLookup;

/// What the lists taken came to.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Lists {
    /// A complete list is held.
    pub(super) landed: bool,
    pub(super) failed: bool,
    /// That list is not the one held before.
    pub(super) apps_changed: bool,
    /// The shells found beside them are not those before.
    pub(super) shells_changed: bool,
}

/// What follows a list, over the application or a test's desk.
pub(super) trait ListDesk {
    /// Look the apps up in the list held now.
    fn look_up_again(&mut self);
    /// Hand the list to everything but Settings.
    fn hand_out(&mut self);
    /// Let go of what waited for a list that failed.
    fn give_up(&mut self);
    fn refresh_settings(&mut self);
}

/// Carry the lists taken to whatever shows them.
pub(super) fn follow_lists(desk: &mut impl ListDesk, lists: Lists) {
    if lists.landed {
        desk.look_up_again();
        desk.hand_out();
    } else if lists.failed {
        desk.give_up();
    }
    if lists.apps_changed || lists.shells_changed {
        desk.refresh_settings();
    }
}

impl ListDesk for AppState {
    fn look_up_again(&mut self) {
        milestone(Milestone::AppsListLanded);
        self.windows.lookup = AppLookup::new(&self.apps.apps);
    }

    fn hand_out(&mut self) {
        let first_list = !self.icons.prefetched;
        self.ask_awaiting_app_icons();
        self.request_program_names(true);
        self.refresh_window_lists();
        self.hand_apps_to_start();
        self.refresh_ring();
        self.start_routine_waiting_for_apps(true);
        self.heal_pins_on_first_list();
        if first_list {
            self.prefetch_first_page_icons();
        }
    }

    fn give_up(&mut self) {
        self.release_awaiting_app_icons();
    }

    fn refresh_settings(&mut self) {
        self.refresh_settings_window();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ListDesk, Lists, follow_lists};
    use crate::app::state::ring::offered_app_names;
    use crate::app::windows::app_lookup::AppLookup;
    use crate::platform::InstalledApp;

    /// The apps held, how they are looked up, and what Settings offered at
    /// each refresh.
    #[derive(Default)]
    struct Desk {
        apps: Vec<InstalledApp>,
        lookup: Option<AppLookup>,
        steps: Vec<&'static str>,
        offered: Vec<Vec<String>>,
    }

    impl ListDesk for Desk {
        fn look_up_again(&mut self) {
            self.steps.push("look up");
            self.lookup = Some(AppLookup::new(&self.apps));
        }
        fn hand_out(&mut self) {
            self.steps.push("hand out");
        }
        fn give_up(&mut self) {
            self.steps.push("give up");
        }
        fn refresh_settings(&mut self) {
            self.steps.push("settings");
            self.offered.extend(self.lookup.as_ref().map(|lookup| offered_app_names(&self.apps, lookup)));
        }
    }

    /// A Store app has no program of its own: only the list tells of it.
    #[test]
    fn a_store_app_of_a_new_list_is_offered_at_once_though_no_shell_changed() {
        let app = |name: &str| InstalledApp {
            display_name: name.to_owned(),
            parsing_name: format!("Contoso.{name}_8wekyb3d8bbwe!App"),
            app_user_model_id: Some(format!("Contoso.{name}_8wekyb3d8bbwe!App")),
            link_target: None,
        };
        let mut desk = Desk { apps: vec![app("Notes")], ..Desk::default() };
        let landed = Lists { landed: true, apps_changed: true, ..Lists::default() };
        follow_lists(&mut desk, landed);
        desk.apps.push(app("Paint"));
        follow_lists(&mut desk, landed);
        assert_eq!(desk.offered, [vec!["Notes".to_owned()], vec!["Notes".to_owned(), "Paint".to_owned()]]);
        assert_eq!(desk.steps[..3], ["look up", "hand out", "settings"]);
    }

    #[test]
    fn settings_follow_a_change_and_not_a_list_that_failed_or_says_the_same() {
        let steps = |lists: Lists| {
            let mut desk = Desk::default();
            follow_lists(&mut desk, lists);
            desk.steps
        };
        assert_eq!(steps(Lists { landed: true, ..Lists::default() }), ["look up", "hand out"]);
        assert_eq!(steps(Lists { failed: true, ..Lists::default() }), ["give up"]);
        assert_eq!(steps(Lists { shells_changed: true, ..Lists::default() }), ["settings"]);
        assert!(steps(Lists::default()).is_empty());
    }
}
