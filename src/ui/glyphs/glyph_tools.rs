//! The glyphs of the Windows tools the side panel can open: Task Manager, the
//! calculator, clipboard history, the emoji panel, the Recycle Bin, the Run
//! dialog, Terminal and Control Panel, the editors' step controls, on the same
//! 20-unit canvas as the rest; and the glyph each built-in action shows.

// -- Crate Imports --
use crate::render::{Glyph, GlyphStep};
use crate::ui::widget::QuickAction;

use GlyphStep::{Arc, Close, Line, Move};

/// A clockwise half arc of radius `r` to `(x, y)`.
const fn half(x: f32, y: f32, r: f32) -> GlyphStep {
    Arc {
        x,
        y,
        radius: r,
        clockwise: true,
        large: false,
    }
}

const fn glyph(steps: &'static [GlyphStep]) -> Glyph {
    Glyph {
        canvas: 20.0,
        steps,
        parts: &[],
    }
}

/// A pulse line in a frame: Task Manager.
pub(in crate::ui) const PULSE: Glyph = glyph(&[
    Move(2.5, 4.0),
    Line(17.5, 4.0),
    Line(17.5, 16.0),
    Line(2.5, 16.0),
    Close,
    Move(4.5, 11.0),
    Line(7.5, 11.0),
    Line(9.0, 7.5),
    Line(11.0, 13.5),
    Line(12.5, 10.0),
    Line(15.5, 10.0),
]);

pub(in crate::ui) const CALCULATOR: Glyph = glyph(&[
    Move(4.5, 2.5),
    Line(15.5, 2.5),
    Line(15.5, 17.5),
    Line(4.5, 17.5),
    Close,
    Move(7.0, 5.5),
    Line(13.0, 5.5),
    Line(13.0, 8.0),
    Line(7.0, 8.0),
    Close,
    Move(7.0, 11.0),
    Line(8.0, 11.0),
    Move(12.0, 11.0),
    Line(13.0, 11.0),
    Move(7.0, 14.5),
    Line(8.0, 14.5),
    Move(12.0, 14.5),
    Line(13.0, 14.5),
]);

pub(in crate::ui) const CLIPBOARD: Glyph = glyph(&[
    Move(7.5, 4.0),
    Line(4.5, 4.0),
    Line(4.5, 17.5),
    Line(15.5, 17.5),
    Line(15.5, 4.0),
    Line(12.5, 4.0),
    Move(7.5, 2.5),
    Line(12.5, 2.5),
    Line(12.5, 5.5),
    Line(7.5, 5.5),
    Close,
    Move(7.5, 10.0),
    Line(12.5, 10.0),
    Move(7.5, 13.5),
    Line(12.5, 13.5),
]);

pub(in crate::ui) const EMOJI: Glyph = glyph(&[
    Move(3.0, 10.0),
    half(17.0, 10.0, 7.0),
    half(3.0, 10.0, 7.0),
    Move(7.5, 8.0),
    Line(7.5, 8.5),
    Move(12.5, 8.0),
    Line(12.5, 8.5),
    Move(7.0, 12.0),
    Arc {
        x: 13.0,
        y: 12.0,
        radius: 3.5,
        clockwise: false,
        large: false,
    },
]);

pub(in crate::ui) const BIN: Glyph = glyph(&[
    Move(3.5, 5.5),
    Line(16.5, 5.5),
    Move(8.0, 5.5),
    Line(8.0, 3.0),
    Line(12.0, 3.0),
    Line(12.0, 5.5),
    Move(5.0, 5.5),
    Line(6.0, 17.0),
    Line(14.0, 17.0),
    Line(15.0, 5.5),
    Move(8.5, 8.5),
    Line(8.5, 14.0),
    Move(11.5, 8.5),
    Line(11.5, 14.0),
]);

/// A frame with a prompt in it: the Run dialog.
pub(in crate::ui) const RUN: Glyph = glyph(&[
    Move(2.5, 4.0),
    Line(17.5, 4.0),
    Line(17.5, 16.0),
    Line(2.5, 16.0),
    Close,
    Move(5.5, 8.0),
    Line(8.5, 10.5),
    Line(5.5, 13.0),
    Move(10.5, 13.0),
    Line(14.5, 13.0),
]);

/// A window with a tab and a prompt: Terminal. The title band's left part is
/// open into the body, the selected tab, which tells it from Run's frame.
pub(in crate::ui) const TERMINAL: Glyph = glyph(&[
    Move(2.5, 3.5),
    Line(17.5, 3.5),
    Line(17.5, 16.5),
    Line(2.5, 16.5),
    Close,
    Move(9.5, 3.5),
    Line(9.5, 7.0),
    Line(17.5, 7.0),
    Move(5.5, 10.0),
    Line(8.5, 12.25),
    Line(5.5, 14.5),
    Move(10.5, 14.5),
    Line(14.5, 14.5),
]);

/// Three sliders, each knob two half arcs: Control Panel, apart from the
/// gear of Windows Settings.
pub(in crate::ui) const SLIDERS: Glyph = glyph(&[
    Move(2.5, 5.0),
    Line(10.0, 5.0),
    Move(10.0, 5.0),
    half(14.0, 5.0, 2.0),
    half(10.0, 5.0, 2.0),
    Move(14.0, 5.0),
    Line(17.5, 5.0),
    Move(2.5, 10.0),
    Line(4.0, 10.0),
    Move(4.0, 10.0),
    half(8.0, 10.0, 2.0),
    half(4.0, 10.0, 2.0),
    Move(8.0, 10.0),
    Line(17.5, 10.0),
    Move(2.5, 15.0),
    Line(11.0, 15.0),
    Move(11.0, 15.0),
    half(15.0, 15.0, 2.0),
    half(11.0, 15.0, 2.0),
    Move(15.0, 15.0),
    Line(17.5, 15.0),
]);

pub(in crate::ui) const CHEVRON_UP: Glyph =
    glyph(&[Move(5.0, 12.5), Line(10.0, 7.5), Line(15.0, 12.5)]);

pub(in crate::ui) const CHEVRON_DOWN: Glyph =
    glyph(&[Move(5.0, 7.5), Line(10.0, 12.5), Line(15.0, 7.5)]);

/// Two plates, one over the other: a copy.
pub(in crate::ui) const DUPLICATE: Glyph = glyph(&[
    Move(7.0, 7.0),
    Line(16.5, 7.0),
    Line(16.5, 16.5),
    Line(7.0, 16.5),
    Close,
    Move(4.0, 13.0),
    Line(3.5, 13.0),
    Line(3.5, 3.5),
    Line(13.0, 3.5),
    Line(13.0, 4.0),
]);

/// The glyph a built-in action shows.
pub(in crate::ui) fn action_glyph(action: QuickAction) -> &'static Glyph {
    use super::{glyph_edit, glyph_set, place_glyphs};
    match action {
        QuickAction::Lock => &glyph_set::LOCK,
        QuickAction::ShowDesktop => &place_glyphs::SHOW_DESKTOP,
        QuickAction::Snip => &glyph_set::CAPTURE,
        QuickAction::SnipRegion => &super::glyph_instruments::REGION,
        QuickAction::SnipWindow => &super::glyph_settings::WINDOW,
        QuickAction::SnipScreen => &glyph_set::DESKTOP,
        QuickAction::SnipAllScreens => &super::glyph_instruments::ALL_SCREENS,
        QuickAction::SnipText => &glyph_edit::LETTERS,
        QuickAction::SnipVideo => &super::glyph_instruments::VIDEO,
        QuickAction::Measure => &super::glyph_instruments::RULER,
        QuickAction::PickColour => &super::glyph_instruments::EYEDROPPER,
        QuickAction::Converter => &super::glyph_instruments::SWAP,
        QuickAction::ColourHistory => &glyph_set::PAGE,
        QuickAction::ModuleHistory => &super::history_glyphs::HISTORY,
        QuickAction::OpenSettings => &glyph_set::SETTINGS,
        QuickAction::SignOut => &glyph_set::SIGN_OUT,
        QuickAction::Restart => &glyph_set::RESTART,
        QuickAction::ShutDown => &glyph_set::POWER,
        QuickAction::OpenHexwayConfig => &glyph_set::PAGE,
        QuickAction::OpenHexwaySettings => &glyph_set::HEXWAY_SETTINGS,
        QuickAction::TaskManager => &PULSE,
        QuickAction::FileExplorer => &glyph_edit::FOLDER,
        QuickAction::Calculator => &CALCULATOR,
        QuickAction::ClipboardHistory => &CLIPBOARD,
        QuickAction::PauseClipboard => &super::status_glyphs::PAUSE,
        QuickAction::ResumeClipboard => &super::status_glyphs::PLAY,
        QuickAction::EmojiPanel => &EMOJI,
        QuickAction::RecycleBin => &BIN,
        QuickAction::RunDialog => &RUN,
        QuickAction::Terminal | QuickAction::TerminalAdmin => &TERMINAL,
        QuickAction::ControlPanel => &SLIDERS,
        QuickAction::TrayIcons | QuickAction::TrayIcon(_) => &CHEVRON_UP,
        QuickAction::QuietMode | QuickAction::FocusSession => &super::shell_glyphs::BELL,
        QuickAction::ReplaceTaskbar | QuickAction::BringBackTaskbar => &glyph_set::DESKTOP,
        QuickAction::SwitchUser => &super::account_glyphs::SWITCH_USER,
        QuickAction::Sleep => &super::account_glyphs::SLEEP,
        QuickAction::Hibernate => &super::account_glyphs::HIBERNATE,
        QuickAction::AccountSettings => &glyph_edit::EXTERNAL,
        QuickAction::PersonalFolder => &place_glyphs::USER_FOLDER,
        QuickAction::Downloads => &place_glyphs::DOWNLOADS,
        QuickAction::Documents => &place_glyphs::DOCUMENTS,
        QuickAction::Pictures => &place_glyphs::PICTURES,
        QuickAction::Music => &place_glyphs::MUSIC,
        QuickAction::Videos => &place_glyphs::VIDEOS,
        QuickAction::ThisPc => &place_glyphs::THIS_PC,
    }
}
