//! Pick from screen for a Hexsnap editor's custom ink, and the keys its
//! popup takes. Hexpick's pick runs in this process, Hexway's or Hexsnap's
//! own alike, over the live screen, the editor's canvas included. While it
//! runs for an editor, a pick goes to that editor's custom ink and nowhere
//! else: no copy, no history, no line on the run chip; once the editor is
//! closed, a pick takes Hexpick's own path. A pick made or cancelled brings
//! the editor forward again; any other end leaves the foreground where the
//! person put it. A pick that
//! cannot open says so in the editor's status bar. The popup has the whole
//! keyboard but the zoom's chords while it is open; its HEX field's
//! clipboard keys go through the clipboard as the text box's do.

// -- Crate Imports --
use super::super::AppState;
use super::super::start_input::PasteTarget;
use super::SnapEditors;
use super::keys::ClipboardAsks;
use crate::app::input_words::start_key_event;
use crate::config::{Module, ModuleSet};
use crate::platform::{KeyEvent, WindowHandle};
use crate::screen_tools::{CloseReason, Pixel};
use crate::ui::EditorOutcome;
use crate::ui::copy::{EDITOR_PICK_REFUSED, Phrase, not_added};

/// Where a picked colour goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PickRoute {
    /// The custom ink of the editor that asked for the pick.
    Ink,
    /// Hexpick's own path: the copy, the history and the run chip.
    Hexpick,
}

/// The route of a pick, by whether an editor asked for it and is still open.
fn pick_route(asked: bool, open: bool) -> PickRoute {
    match asked && open {
        true => PickRoute::Ink,
        false => PickRoute::Hexpick,
    }
}

/// Whether a pick that `ended` brings its editor forward: only a pick made
/// or one cancelled from inside. A window that took the foreground, a
/// capture handed on, a change of screens or a grab that never opened leave
/// the foreground where the person put it.
fn comes_forward(ended: Option<CloseReason>) -> bool {
    matches!(ended, Some(CloseReason::Finished | CloseReason::Cancelled))
}

impl SnapEditors {
    /// No editor open yet, with the modules the install has.
    pub(in crate::app::state) fn starting(installed: ModuleSet) -> SnapEditors {
        SnapEditors { installed, ..SnapEditors::default() }
    }

    pub(in crate::app::state) fn installed(&self) -> ModuleSet {
        self.installed
    }
}

impl AppState {
    /// Pick from screen was asked on the editor `window`: Hexpick's pick
    /// opens for its custom ink, unless a screen tool is open or on its way,
    /// the pick is refused or Hexpick is not added, which the status bar says.
    pub(super) fn pick_for_ink(&mut self, window: WindowHandle) {
        let added = self.snap_editors.installed.has(Module::Hexpick);
        let free = added && !self.screen_tool.holds_bars();
        if free {
            self.snap_editors.picking = Some(window);
            self.toggle_editor_pick();
        }
        if free && self.screen_tool.holds_bars() {
            return;
        }
        self.snap_editors.picking = None;
        let line = if added { Phrase::new(EDITOR_PICK_REFUSED) } else { not_added(Module::Hexpick) }.render(self.catalog());
        if let Some(editor) = self.snap_editors.find_mut(window) {
            editor.view.set_outcome(Some((line, true)));
            window.invalidate_all();
        }
    }

    /// A colour was picked: while an editor asked for it and is still open,
    /// it becomes that editor's custom ink, or its selection's ink. Whether
    /// it was taken, when nothing else may be done with it; else Hexpick's
    /// own path runs.
    pub(in crate::app::state) fn give_pick_to_editor(&mut self, colour: Pixel) -> bool {
        let picking = self.snap_editors.picking;
        let open = picking.is_some_and(|window| self.snap_editors.holds(window));
        let (PickRoute::Ink, Some(window)) = (pick_route(picking.is_some(), open), picking) else {
            self.snap_editors.picking = None;
            return false;
        };
        if let Some(editor) = self.snap_editors.find_mut(window) {
            let outcome = editor.view.take_picked_ink(colour);
            let measure = self.render_device.text_core().measure_context();
            editor.view.act(&mut editor.document, &measure, outcome);
            window.invalidate_all();
        }
        true
    }

    /// The screen tool's session `ended`, or its grab never opened (none):
    /// an editor that asked for a pick draws again, and comes forward when
    /// the pick was made or cancelled from inside it.
    pub(in crate::app::state) fn end_ink_pick(&mut self, ended: Option<CloseReason>) {
        let Some(window) = self.snap_editors.picking.take().filter(|window| self.snap_editors.holds(*window)) else {
            return;
        };
        if comes_forward(ended) {
            window.request_foreground();
        }
        window.invalidate_all();
    }

    /// A key on the editor `window` while its custom ink's popup is open.
    pub(super) fn key_in_ink_popup(&mut self, window: WindowHandle, event: KeyEvent) {
        let Some(key) = start_key_event(event) else {
            return;
        };
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        let measure = self.render_device.text_core().measure_context();
        let mut asks = ClipboardAsks::default();
        let effect = editor.view.ink_popup_key(key, &mut asks);
        if effect.redraw | editor.view.act(&mut editor.document, &measure, effect.outcome) {
            window.invalidate_all();
        }
        let serial = editor.serial;
        if let Some(text) = asks.put {
            self.copy_to_clipboard(window, text);
        }
        if asks.paste {
            self.paste_from_clipboard(window, PasteTarget::Editor(serial));
        }
        if effect.outcome == EditorOutcome::PickInk {
            self.pick_for_ink(window);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PickRoute, comes_forward, pick_route};
    use crate::screen_tools::CloseReason;

    #[test]
    fn a_pick_is_the_ink_only_while_the_editor_that_asked_is_open_and_otherwise_takes_hexpick_s_path() {
        let routes = [(true, true, PickRoute::Ink), (true, false, PickRoute::Hexpick), (false, false, PickRoute::Hexpick)];
        for (asked, open, route) in routes {
            assert_eq!(pick_route(asked, open), route, "asked {asked}, open {open}");
        }
    }

    #[test]
    fn the_editor_comes_forward_only_after_a_pick_made_or_cancelled_from_inside() {
        let ends = [
            (Some(CloseReason::Finished), true),
            (Some(CloseReason::Cancelled), true),
            (Some(CloseReason::FocusLost), false),
            (Some(CloseReason::HandedOn), false),
            (Some(CloseReason::ScreensChanged), false),
            (None, false),
        ];
        for (ended, forward) in ends {
            assert_eq!(comes_forward(ended), forward, "{ended:?}");
        }
    }
}
