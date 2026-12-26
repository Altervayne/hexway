//! The `app-menus` worker: the menu bar of the program in front, read and
//! used off the UI thread, since a program that hangs is waited for once. It
//! runs from the first time a menu bar is wanted. It serves requests in their
//! order, so a menu is told it closed before the next one opens, and keeps the
//! use of one window's menus from its first submenu to its close or its
//! choice.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use super::NamedWindow;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::windows::app_menus::is_usable;
use crate::platform::{ForeignWindow, MenuChoice, MenuEntry, MenuHeld, MenuSession, MenuStep, MenuTrouble, SystemEvent, accepts_messages, read_app_menu};

/// A window as it came to the front: one read is for one of these.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::app) struct MenuKey {
    pub(super) named: NamedWindow,
    pub(super) front: u64,
}

/// What the worker is asked: a menu bar as it stands, a submenu opened, the
/// open one closed, or an entry chosen.
pub(in crate::app) enum MenuRequest {
    Read(MenuKey),
    /// Every submenu of the menu bar in `tops`, before the menu takes the front.
    Begin { named: NamedWindow, turn: u64, tops: Vec<MenuStep> },
    Open { named: NamedWindow, way: Vec<MenuStep> },
    End,
    Choose { named: NamedWindow, choice: MenuChoice },
}

pub(in crate::app) enum MenuOutcome {
    /// The menu bar, `None` when there is none to show.
    Read(MenuKey, Option<Vec<MenuEntry>>),
    Begun { named: NamedWindow, turn: u64, held: Result<Vec<(usize, MenuHeld)>, MenuTrouble> },
    Opened { named: NamedWindow, way: Vec<MenuStep>, held: MenuHeld },
    Ended,
    Chosen(NamedWindow, Result<(), MenuTrouble>),
}

/// The worker and its answers.
pub(in crate::app) struct AppMenusWorker {
    pub(in crate::app) worker: RequestWorker<MenuRequest>,
    outcomes: OutcomeQueue<MenuOutcome>,
}

/// Serve one request with the use of a menu bar under way, if any.
fn serve(request: MenuRequest, using: &mut Option<MenuSession>) -> MenuOutcome {
    match request {
        MenuRequest::Read(key) => MenuOutcome::Read(key, usable_menu(key.named.window)),
        MenuRequest::Begin { named, turn, tops } => {
            let held = with_session(named.window, using, |session| session.open_ahead(&tops));
            MenuOutcome::Begun { named, turn, held }
        }
        MenuRequest::Open { named, way } => {
            let held = with_session(named.window, using, |session| session.open(&way));
            MenuOutcome::Opened { named, way, held }
        }
        MenuRequest::End => {
            *using = None;
            MenuOutcome::Ended
        }
        MenuRequest::Choose { named, choice } => {
            session_of(named.window, using);
            let chosen = using.take().ok_or(MenuTrouble::Gone).and_then(|session| session.choose(&choice));
            MenuOutcome::Chosen(named, chosen)
        }
    }
}

/// The menu bar of `window`, when it is worth showing and the window is one
/// Hexway may send to.
fn usable_menu(window: ForeignWindow) -> Option<Vec<MenuEntry>> {
    let bar = read_app_menu(window).filter(|bar| is_usable(&bar.entries, bar.cut))?;
    accepts_messages(window).then_some(bar.entries)
}

/// Do `act` in the use of the menus of `window`; one whose menu bar is another
/// by now is over, so the next begins on the one it has.
fn with_session<Held>(
    window: ForeignWindow,
    using: &mut Option<MenuSession>,
    act: impl FnOnce(&mut MenuSession) -> Result<Held, MenuTrouble>,
) -> Result<Held, MenuTrouble> {
    let held = session_of(window, using).ok_or(MenuTrouble::Gone).and_then(act);
    if matches!(held, Err(MenuTrouble::Gone)) {
        *using = None;
    }
    held
}

/// The use of the menus of `window`, ending that of another's first.
fn session_of(window: ForeignWindow, using: &mut Option<MenuSession>) -> Option<&mut MenuSession> {
    if using.as_ref().is_none_or(|session| session.window() != window) {
        *using = None;
        *using = MenuSession::new(window);
    }
    using.as_mut()
}

impl AppState {
    /// Ask the worker, starting it the first time. Returns whether it was
    /// asked.
    pub(super) fn ask_app_menus(&mut self, request: MenuRequest) -> bool {
        if self.workers.app_menus.is_none() {
            let outcomes = outcome_queue();
            let poster = self.host.handle().worker_poster();
            let notify = move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: an app's menus could not be reported: {error}");
                }
            };
            let mut using = None;
            let serve = move |request: MenuRequest, _: &_| serve(request, &mut using);
            match RequestWorker::spawn("app-menus", ServeOrder::InOrderPromptly, Arc::clone(&outcomes), notify, serve) {
                Ok(worker) => self.workers.app_menus = Some(AppMenusWorker { worker, outcomes }),
                Err(error) => eprintln!("hexway: apps' menus cannot be read: {error}"),
            }
        }
        self.workers.app_menus.as_ref().is_some_and(|menus| menus.worker.request(request))
    }

    /// Take what the worker answered.
    pub(in crate::app::state) fn drain_app_menus(&mut self) {
        let outcomes = self.workers.app_menus.as_ref().map(|menus| take_outcomes(&menus.outcomes));
        for outcome in outcomes.unwrap_or_default() {
            match outcome {
                MenuOutcome::Read(key, entries) => self.note_menu_bar(key, entries),
                MenuOutcome::Begun { named, turn, held } => self.note_menus_begun((named, turn), held),
                MenuOutcome::Opened { named, way, held } => self.note_menu_opened(named, &way, held),
                MenuOutcome::Ended | MenuOutcome::Chosen(_, Ok(())) => {}
                MenuOutcome::Chosen(named, Err(trouble)) => self.note_menu_not_chosen(named, trouble),
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MenuChoice, MenuKey, MenuOutcome, MenuRequest, MenuTrouble, NamedWindow, serve};
    use crate::platform::ForeignWindow;

    #[test]
    fn a_window_that_is_gone_answers_every_request_with_nothing_done() {
        let named = NamedWindow { window: ForeignWindow::for_test(0, 1), generation: 3 };
        let mut using = None;
        assert!(matches!(serve(MenuRequest::Read(MenuKey { named, front: 1 }), &mut using), MenuOutcome::Read(_, None)));
        let opened = serve(MenuRequest::Open { named, way: vec![(0, String::new())] }, &mut using);
        assert!(matches!(opened, MenuOutcome::Opened { held: Err(MenuTrouble::Gone), .. }));
        let begun = serve(MenuRequest::Begin { named, turn: 4, tops: Vec::new() }, &mut using);
        assert!(matches!(begun, MenuOutcome::Begun { turn: 4, held: Err(MenuTrouble::Gone), .. }));
        let choice = MenuChoice { path: vec![0, 0], parents: vec![String::new()], command: 1, words: String::new() };
        assert!(matches!(serve(MenuRequest::Choose { named, choice }, &mut using), MenuOutcome::Chosen(_, Err(MenuTrouble::Gone))));
        assert!(matches!(serve(MenuRequest::End, &mut using), MenuOutcome::Ended) && using.is_none());
    }
}
