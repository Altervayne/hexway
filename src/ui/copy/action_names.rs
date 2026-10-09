//! The quick actions as Start's results name them, in the order they rank
//! among equals: Hexway's own settings come before Windows'. An action that
//! ends the session asks its question first.

// -- Crate Imports --
use crate::ui::widget::QuickAction;

/// A quick action's name, and the question it asks before it runs.
pub struct QuickActionCopy {
    pub action: QuickAction,
    pub name: &'static str,
    pub question: Option<&'static str>,
}

const fn named(action: QuickAction, name: &'static str) -> QuickActionCopy {
    QuickActionCopy {
        action,
        name,
        question: None,
    }
}

const fn asked(action: QuickAction, name: &'static str, question: &'static str) -> QuickActionCopy {
    QuickActionCopy {
        action,
        name,
        question: Some(question),
    }
}

pub const QUICK_ACTIONS: &[QuickActionCopy] = &[
    named(QuickAction::OpenHexwaySettings, "Hexway settings"),
    named(QuickAction::Lock, "Lock"),
    named(QuickAction::ShowDesktop, "Show desktop"),
    named(QuickAction::Snip, "Snip"),
    named(QuickAction::OpenSettings, "Windows Settings"),
    named(QuickAction::OpenHexwayConfig, "config.ini"),
    asked(QuickAction::SignOut, "Sign out", "Sign out?"),
    asked(QuickAction::Restart, "Restart", "Restart?"),
    asked(QuickAction::ShutDown, "Shut down", "Shut down?"),
];
