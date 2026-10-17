//! The session actions: lock, sign out, switch user, sleep and hibernate.
//! Start hides first. One Windows turns off here (a policy, a remote session,
//! safe mode, a PC that cannot sleep or does not offer Hibernate) does
//! nothing and says why on the run chip, wherever it was asked for. Sleep
//! and Hibernate return only once the PC wakes, so they run on a thread of
//! their own, never the UI thread.

// -- Crate Imports --
use super::AppState;
use crate::locale::TextKey;
use crate::platform::{lock_workstation, sign_out, suspend, switch_user};
use crate::ui::copy::Phrase;
use crate::ui::{OffReason, QuickAction};

impl AppState {
    /// Run `action`, a session action, unless Windows turns it off here.
    pub(super) fn run_session_action(&mut self, action: QuickAction) {
        if self.start.visible {
            self.hide_start_now();
        }
        let view = self.account_view();
        let off = match action {
            QuickAction::Lock => view.sessions.lock,
            QuickAction::SignOut => view.sessions.sign_out,
            QuickAction::SwitchUser => view.sessions.switch_user,
            QuickAction::Sleep => view.power.sleep,
            QuickAction::Hibernate => (!view.power.hibernate).then_some(OffReason::TurnedOff),
            _ => Some(OffReason::TurnedOff),
        };
        if let Some(reason) = off {
            self.say_on_chip(Phrase::new(action_name(action)), Phrase::new(reason_line(reason)));
            return;
        }
        let done = match action {
            QuickAction::Lock => lock_workstation(),
            QuickAction::SignOut => sign_out(),
            QuickAction::SwitchUser => switch_user(),
            _ => {
                let hibernate = action == QuickAction::Hibernate;
                let spawned = std::thread::Builder::new().name("suspend".to_owned()).spawn(move || {
                    if let Err(error) = suspend(hibernate) {
                        eprintln!("hexway: {error}");
                    }
                });
                if let Err(error) = spawned {
                    eprintln!("hexway: sleep could not start: {error}");
                }
                return;
            }
        };
        if let Err(error) = done {
            eprintln!("hexway: {error}");
        }
    }
}

/// A session action's name, as Start's results and menus give it.
fn action_name(action: QuickAction) -> TextKey {
    match action {
        QuickAction::Lock => TextKey::new("action.lock"),
        QuickAction::SignOut => TextKey::new("action.sign_out"),
        QuickAction::SwitchUser => TextKey::new("action.switch_user"),
        QuickAction::Sleep => TextKey::new("action.sleep"),
        _ => TextKey::new("action.hibernate"),
    }
}

/// Why it is off, as its menu row says it.
fn reason_line(reason: OffReason) -> TextKey {
    match reason {
        OffReason::TurnedOff => TextKey::new("start.account.turned_off"),
        OffReason::RemoteSession => TextKey::new("start.account.remote_session"),
        OffReason::CannotSleep => TextKey::new("start.account.cannot_sleep"),
        OffReason::PowerButtonSleeps => TextKey::new("start.account.power_button_sleeps"),
    }
}
