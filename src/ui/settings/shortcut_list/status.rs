//! The line a shortcut's row carries under its help when it is not simply
//! working: the clash it wins or loses, the refusal, what it waits on, the
//! global chord that shadows it; and the tag after its label that goes with
//! it. The words name the other shortcut by what a person calls it.

// -- Crate Imports --
use super::entry::{is_window_key, line_of};
use super::keys::{Chord, chord_text};
use super::line::{Holder, LineState};
use crate::config::{HotkeyChord, Module};
use crate::locale::Catalog;
use crate::ui::controls::wrap;
use crate::ui::settings::copy;
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::outcome::HotkeyTarget;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::RowId;

/// How a state line is inked: a reason waits, a warning is the accent, a
/// refusal is the critical colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Tone {
    Reason,
    Warning,
    Critical,
    /// A way to the list, drawn as a link rather than a state.
    Link,
}

/// The tag after a row's label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct Badge {
    pub(in crate::ui) text: String,
    pub(in crate::ui) critical: bool,
}

/// A row's state, said once; `lines` is its text wrapped for the row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct RowStatus {
    pub(in crate::ui) tone: Tone,
    pub(in crate::ui) text: String,
    pub(in crate::ui) lines: Vec<String>,
    pub(in crate::ui) badge: Option<Badge>,
}

/// Where the line is drawn: its row's line height and the room its glyph
/// keeps before its words.
pub(in crate::ui) const STATUS_LINE: f32 = 16.0;
pub(in crate::ui) const STATUS_INSET: f32 = 20.0;

/// What the row `id` on `page` says under its help: on the Keyboard page the
/// state its shortcut is in; on the pages that hold Start's, the hives', the
/// ring's, Hexpick's and Hexspan's shortcuts, the way to the list.
pub(in crate::ui) fn row_status(model: &SettingsModel, id: RowId, page: Page, catalog: &Catalog) -> Option<RowStatus> {
    if page == Page::Keyboard {
        return state_status(model, id, catalog);
    }
    let leads = matches!(
        (page, id),
        (Page::Start, RowId::StartHotkey)
            | (Page::Hives, RowId::PutBackHotkey)
            | (Page::QuickRing, RowId::RingHotkey)
            | (Page::Hexpick, RowId::PickHotkey)
            | (Page::Hexspan, RowId::MeasureHotkey)
    );
    leads.then(|| RowStatus {
        tone: Tone::Link,
        text: catalog.text(copy::SHORTCUT_SEE_ALL).to_owned(),
        lines: Vec::new(),
        badge: None,
    })
}

/// The module row `id`'s shortcut needs, when it is not added.
pub(in crate::ui) fn missing_module(model: &SettingsModel, id: RowId) -> Option<Module> {
    match line_of(model, id)?.1.state {
        LineState::NotAdded(module) => Some(module),
        _ => None,
    }
}

fn state_status(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<RowStatus> {
    let (_, line) = line_of(model, id)?;
    let chord = |chord: &HotkeyChord| chord_text(&Chord::of_hotkey(*chord), catalog);
    let (tone, text, badge) = match &line.state {
        // A module not added is said in the help's place, with its card's link.
        LineState::Working | LineState::NotAdded(_) => return None,
        LineState::ClashKept(other) => {
            (Tone::Warning, catalog.fill(copy::STATE_CLASH_KEPT, [&holder_name(other, catalog)]), None)
        }
        LineState::ClashLost { other, chord: held } => {
            let text = catalog.fill(copy::STATE_CLASH_LOST, [&holder_name(other, catalog), &chord(held)]);
            (Tone::Critical, text, Some(not_working(catalog)))
        }
        LineState::TakenByApp(held) => {
            (Tone::Critical, catalog.fill(copy::STATE_TAKEN_BY_APP, [&chord(held)]), Some(not_working(catalog)))
        }
        LineState::Refused { chord: held, reason } => {
            (Tone::Critical, catalog.fill(copy::STATE_REFUSED, [&chord(held), reason]), Some(not_working(catalog)))
        }
        LineState::Pending(held) => (Tone::Reason, catalog.fill(copy::STATE_PENDING, [&chord(held)]), None),
        LineState::WaitsForTray(held) => {
            (Tone::Reason, catalog.fill(copy::STATE_WAITS_FOR_TRAY, [&chord(held)]), Some(inactive(catalog)))
        }
        LineState::WaitsForDock(held) => {
            (Tone::Reason, catalog.fill(copy::STATE_WAITS_FOR_DOCK, [&chord(held)]), Some(inactive(catalog)))
        }
        LineState::WaitsToRun(held) => {
            (Tone::Reason, catalog.fill(copy::STATE_WAITS_TO_RUN, [&chord(held)]), Some(inactive(catalog)))
        }
        LineState::WaitsForWindows => {
            (Tone::Reason, catalog.text(copy::STATE_WAITS_FOR_WINDOWS).to_owned(), Some(inactive(catalog)))
        }
        LineState::Shadowed { by, chord: held } => {
            let key = if is_window_key(line) { copy::STATE_SHADOWED_WINDOW } else { copy::STATE_SHADOWED_TOOL };
            (Tone::Warning, catalog.fill(key, [&holder_name(by, catalog), &chord(held)]), None)
        }
    };
    Some(RowStatus { tone, text, lines: Vec::new(), badge })
}

fn not_working(catalog: &Catalog) -> Badge {
    Badge { text: catalog.text(copy::BADGE_NOT_WORKING).to_owned(), critical: true }
}

fn inactive(catalog: &Catalog) -> Badge {
    Badge { text: catalog.text(copy::BADGE_INACTIVE).to_owned(), critical: false }
}

/// Wrap the status of `status` to `width`, after its glyph's inset.
pub(in crate::ui) fn wrap_status(status: &mut RowStatus, width: f32, measure: &dyn Fn(&str) -> f32) {
    status.lines = wrap(measure, &status.text, (width - STATUS_INSET).max(80.0));
}

/// A shortcut named as the person knows it: "Hive: Music".
fn holder_name(holder: &Holder, catalog: &Catalog) -> String {
    let name = holder.name.as_deref().unwrap_or_default();
    match &holder.target {
        HotkeyTarget::Start => catalog.text(copy::HOLDER_START).to_owned(),
        HotkeyTarget::PutBack => catalog.text(copy::HOLDER_PUT_BACK).to_owned(),
        HotkeyTarget::Quiet => catalog.text(copy::HOLDER_QUIET).to_owned(),
        HotkeyTarget::Tray => catalog.text(copy::HOLDER_TRAY).to_owned(),
        HotkeyTarget::DockStep => catalog.text(copy::HOLDER_DOCK_STEP).to_owned(),
        HotkeyTarget::History => catalog.text(copy::HOLDER_HISTORY).to_owned(),
        HotkeyTarget::QuickRing => catalog.text(copy::HOLDER_RING).to_owned(),
        HotkeyTarget::Measure => catalog.text(copy::HOLDER_MEASURE).to_owned(),
        HotkeyTarget::Pick => catalog.text(copy::HOLDER_PICK).to_owned(),
        HotkeyTarget::Snap => catalog.text(copy::HOLDER_SNAP).to_owned(),
        HotkeyTarget::Clipboard => catalog.text(copy::HOLDER_BOARD).to_owned(),
        HotkeyTarget::Hive(_) => catalog.fill(copy::HOLDER_HIVE, [name]),
        HotkeyTarget::Routine(_) => catalog.fill(copy::HOLDER_ROUTINE, [name]),
    }
}
