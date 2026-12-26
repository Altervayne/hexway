//! What a close request does, decided by the surface it names and where it
//! came from. The person's own close command (Alt+F4) on any of Hexway's
//! surfaces does what Esc does there; on one that answers no keys, the host
//! included, it does nothing. The settings window, the editor window and a
//! Hexsnap editor are ordinary windows: a close from anywhere, its own
//! caption, a taskbar or another tool, closes the one it names and nothing
//! else. Only an external
//! close of any other window ends the app, so a surface added later can
//! never quit Hexway by default. Closing the window list surface or the
//! status window gives the focus back before it leaves or hides.

// -- Crate Imports --
use super::AppState;
use super::settings_window::Pane;
use super::surface_exit::{ClosePlan, CloseStep, close_steps};
use crate::platform::{CloseSource, WindowHandle};

// #################
// # Close routing #
// #################

/// The surface a close request names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Surface {
    Start,
    /// The window list's picker, menus and overflow list.
    Flyout,
    /// The status window: the calendar.
    Status,
    /// The notch's window, the shelf's card open on it or not.
    Shelf,
    /// The window that holds the keyboard for a bar.
    KeyHolder,
    /// The never-shown host.
    Host,
    /// The settings window.
    Settings,
    /// The editor window, or the colour history window.
    Record,
    /// A Hexsnap editor's window.
    SnapEditor,
    /// A bar, the run chip, or a click-through window: none takes keys.
    Other,
}

/// The outcome of a close request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CloseAction {
    /// Dismiss Start, as Escape does.
    HideStart,
    /// Close the window list surface, the focus going back, as Escape does.
    CloseFlyout,
    /// Close the status window, the focus going back, as Escape does.
    CloseStatus,
    /// Close the shelf's card, the focus going back, as Escape does.
    CloseShelf,
    /// Take the keyboard off the bar, the focus going back, as Escape does.
    LeaveBar,
    /// Close the settings window, and only it.
    CloseSettings,
    /// Close the editor window, and only it.
    CloseRecord,
    /// Close that Hexsnap editor, and only it.
    CloseSnapEditor,
    /// Nothing to dismiss.
    Ignore,
    /// End the app.
    Exit,
}

/// Route a close request. The settings window, the editor window and a
/// Hexsnap editor close whatever asks; an external `WM_CLOSE` on any other
/// window ends the app.
pub(super) fn route_close_request(surface: Surface, source: CloseSource) -> CloseAction {
    match (surface, source) {
        (Surface::Settings, _) => CloseAction::CloseSettings,
        (Surface::Record, _) => CloseAction::CloseRecord,
        (Surface::SnapEditor, _) => CloseAction::CloseSnapEditor,
        (_, CloseSource::External) => CloseAction::Exit,
        (Surface::Start, CloseSource::User) => CloseAction::HideStart,
        (Surface::Flyout, CloseSource::User) => CloseAction::CloseFlyout,
        (Surface::Status, CloseSource::User) => CloseAction::CloseStatus,
        (Surface::Shelf, CloseSource::User) => CloseAction::CloseShelf,
        (Surface::KeyHolder, CloseSource::User) => CloseAction::LeaveBar,
        (Surface::Host | Surface::Other, CloseSource::User) => CloseAction::Ignore,
    }
}

/// Which surface `window` is, Start's, the window list surface's, the host's
/// and the settings window's being `start`, `flyout`, `host` and `settings`.
fn surface_named<Window: PartialEq>(
    window: Window,
    start: Window,
    flyout: Window,
    host: Window,
    settings: Option<Window>,
) -> Surface {
    if settings.is_some_and(|settings| settings == window) {
        Surface::Settings
    } else if window == start {
        Surface::Start
    } else if window == flyout {
        Surface::Flyout
    } else if window == host {
        Surface::Host
    } else {
        Surface::Other
    }
}

impl AppState {
    /// Which of Hexway's surfaces `window` is.
    pub(super) fn surface_of(&self, window: WindowHandle) -> Surface {
        if window == self.status_flyout.handle {
            return Surface::Status;
        }
        if self.shelf.notch.as_ref().is_some_and(|instance| instance.handle == window) {
            return Surface::Shelf;
        }
        if self.is_key_holder(window) {
            return Surface::KeyHolder;
        }
        if self.snap_editors.holds(window) {
            return Surface::SnapEditor;
        }
        let editors = Pane::ALL.into_iter().filter(|pane| *pane != Pane::Settings);
        if editors.filter_map(|pane| self.settings_app.pane(pane)).any(|instance| instance.handle == window) {
            return Surface::Record;
        }
        surface_named(
            window,
            self.start.handle,
            self.flyout.handle,
            self.host.handle(),
            self.settings_app.instance.as_ref().map(|instance| instance.handle),
        )
    }
}

// #######################
// # Closing the surface #
// #######################

/// The steps that close the window list surface, as `plan` says, the focus
/// going back when `give_focus_back` asks: its submenu goes first, with the
/// menu's exit or at once, then the steps any window closes with.
pub(super) fn flyout_close_steps(give_focus_back: bool, plan: ClosePlan) -> Vec<CloseStep> {
    std::iter::once(CloseStep::Submenu).chain(close_steps(give_focus_back, plan).iter().copied()).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        CloseAction, ClosePlan, CloseStep, Surface, flyout_close_steps, route_close_request,
        surface_named,
    };
    use crate::platform::CloseSource;

    #[test]
    fn an_external_close_exits_on_every_surface_but_settings() {
        for surface in [
            Surface::Start,
            Surface::Flyout,
            Surface::Status,
            Surface::Host,
            Surface::Other,
        ] {
            assert_eq!(
                route_close_request(surface, CloseSource::External),
                CloseAction::Exit,
                "{surface:?}"
            );
        }
    }

    #[test]
    fn the_users_close_does_what_escape_does_and_never_quits_from_a_surface() {
        let user = |surface| route_close_request(surface, CloseSource::User);
        assert_eq!(user(Surface::Start), CloseAction::HideStart);
        assert_eq!(user(Surface::Flyout), CloseAction::CloseFlyout);
        assert_eq!(user(Surface::Status), CloseAction::CloseStatus);
        assert_eq!(user(Surface::Other), CloseAction::Ignore);
        assert_eq!(user(Surface::Host), CloseAction::Ignore);
    }

    #[test]
    fn each_of_hexways_windows_is_its_own_surface() {
        let surface = |window| surface_named(window, 1, 2, 3, Some(5));
        assert_eq!(surface(1), Surface::Start);
        assert_eq!(surface(5), Surface::Settings);
        assert_eq!(surface_named(5, 1, 2, 3, None), Surface::Other);
        assert_eq!(surface(2), Surface::Flyout);
        assert_eq!(surface(3), Surface::Host);
        assert_eq!(surface(4), Surface::Other);
    }

    #[test]
    fn closing_settings_from_anywhere_closes_only_settings() {
        for source in [CloseSource::User, CloseSource::External] {
            assert_eq!(
                route_close_request(Surface::Settings, source),
                CloseAction::CloseSettings
            );
        }
    }

    #[test]
    fn alt_f4_or_any_close_on_the_editor_window_closes_only_it() {
        for source in [CloseSource::User, CloseSource::External] {
            assert_eq!(route_close_request(Surface::Record, source), CloseAction::CloseRecord);
        }
    }

    #[test]
    fn alt_f4_esc_its_close_cell_or_any_close_on_a_hexsnap_editor_closes_only_it() {
        for source in [CloseSource::User, CloseSource::External] {
            let action = route_close_request(Surface::SnapEditor, source);
            assert_eq!(action, CloseAction::CloseSnapEditor, "{source:?}: never Exit, never another window");
        }
    }

    #[test]
    fn the_submenu_goes_first_and_the_focus_goes_back_before_the_surface_hides() {
        use CloseStep::{ClearPresence, Hide, Leave, ReturnFocus, Submenu};
        let exit = |return_focus| ClosePlan::ExitAfterFocus { return_focus };
        assert_eq!(flyout_close_steps(true, exit(true)), [Submenu, ReturnFocus, Leave]);
        assert_eq!(flyout_close_steps(false, exit(false)), [Submenu, Leave], "a choice hands the focus over");
        assert_eq!(flyout_close_steps(true, ClosePlan::HideNow), [Submenu, ReturnFocus, Hide, ClearPresence]);
        assert_eq!(flyout_close_steps(false, ClosePlan::HideNow), [Submenu, Hide, ClearPresence], "no opacity left");
    }
}
