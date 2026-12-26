//! What a launch and a placement report, as phrases the chip words in the
//! language active when it is drawn: why a launch failed, how a quick command
//! run on its own failed, and why a step's window stayed where its app put it.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};
use crate::ui::copy::Phrase;

const NOT_FOUND: TextKey = TextKey::new("launch.not_found");
const DENIED: TextKey = TextKey::new("launch.denied");
const NO_APP: TextKey = TextKey::new("launch.no_app");
const ERROR: TemplateKey<1> = TemplateKey::new("launch.error", ["code"]);
const STEP_FAILED: TemplateKey<2> = TemplateKey::new("launch.step_failed", ["step", "reason"]);
const COMMAND_FAILED: TemplateKey<2> =
    TemplateKey::new("launch.command_failed", ["name", "reason"]);
const ENDED_WITH_CODE: TemplateKey<1> = TemplateKey::new("launch.ended_with_code", ["code"]);
const DECLINED: TextKey = TextKey::new("routine.declined");

pub(super) const CLOSED: TemplateKey<1> = TemplateKey::new("place.closed", ["step"]);
pub(super) const ADMINISTRATOR: TemplateKey<1> = TemplateKey::new("place.administrator", ["step"]);
pub(super) const NOT_RESPONDING: TemplateKey<1> =
    TemplateKey::new("place.not_responding", ["step"]);
pub(super) const BEING_MOVED: TemplateKey<1> = TemplateKey::new("place.being_moved", ["step"]);
pub(super) const NO_SCREEN_READ: TemplateKey<1> =
    TemplateKey::new("place.no_screen_read", ["step"]);
pub(super) const NO_ARRANGER: TemplateKey<1> = TemplateKey::new("place.no_arranger", ["step"]);
pub(super) const NOT_MOVED: TemplateKey<1> = TemplateKey::new("place.not_moved", ["step"]);
pub(super) const UNMOVED: TemplateKey<1> = TemplateKey::new("place.unmoved", ["step"]);
pub(super) const SCREEN_GONE: TemplateKey<1> = TemplateKey::new("place.screen_gone", ["step"]);
/// A window asked to close has a dialog up, which must be answered first.
pub(super) const HELD_BY_DIALOG: TemplateKey<1> = TemplateKey::new("window_menu.held_by_dialog", ["window"]);
/// The same, asked for anything but to close.
pub(super) const ACT_HELD_BY_DIALOG: TemplateKey<1> = TemplateKey::new("window_menu.act_held_by_dialog", ["window"]);
/// A line of an app's own menu that was not sent: another stands in its place or
/// it is dimmed, the app did not answer in time, it takes nothing from Hexway,
/// or it did not come to the front.
pub(super) const ENTRY_GONE: TemplateKey<1> = TemplateKey::new("window_menu.entry_gone", ["window"]);
pub(super) const ENTRY_NO_ANSWER: TemplateKey<1> = TemplateKey::new("window_menu.entry_no_answer", ["window"]);
pub(super) const ENTRY_REFUSED: TemplateKey<1> = TemplateKey::new("window_menu.entry_refused", ["window"]);
pub(super) const ENTRY_BEHIND: TemplateKey<1> = TemplateKey::new("window_menu.entry_behind", ["window"]);

/// Why a step's window was not placed, by the template that says it.
pub(super) fn not_placed(key: TemplateKey<1>, label: &Phrase) -> Phrase {
    Phrase::new(key).with_phrase("step", label.clone())
}

/// What a launch's failure code means.
fn failure_phrase(code: u32) -> Phrase {
    match code {
        2 | 3 => Phrase::new(NOT_FOUND),
        5 => Phrase::new(DENIED),
        1155 => Phrase::new(NO_APP),
        _ => Phrase::new(ERROR).with("code", format!("0x{code:08X}")),
    }
}

/// A launch named `label` that failed with `code`.
pub(super) fn launch_failed(label: &str, code: u32) -> Phrase {
    Phrase::new(STEP_FAILED)
        .with("step", label)
        .with_phrase("reason", failure_phrase(code))
}

/// A hidden run that ended with a code that is not 0.
pub(super) fn ended_with_code(code: i32) -> Phrase {
    Phrase::new(ENDED_WITH_CODE).with("code", code.to_string())
}

/// The administrator prompt was declined.
pub(super) fn declined() -> Phrase {
    Phrase::new(DECLINED)
}

/// A quick command named `name` that failed, and why.
pub(super) fn command_failed(name: &str, reason: Phrase) -> Phrase {
    Phrase::new(COMMAND_FAILED)
        .with("name", name)
        .with_phrase("reason", reason)
}
