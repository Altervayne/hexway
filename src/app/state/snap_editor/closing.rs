//! Closing the Hexsnap editors. A close first commits an open text box, so
//! its text counts; an editor then holding edits (a crop being drawn among
//! them) shows the band that asks first, and comes forward. A close asked
//! again while the band shows changes nothing; one asked while an output is
//! under way waits for it to end, and is asked again then. Discard closes
//! with nothing written; Cancel keeps the window. As an editor goes, the
//! clipboard follows its last edit, or lists the image it still holds,
//! unless it was discarded, its caret is let go, its surface goes before its
//! window, and what it closed with is written to `[editor]`; the last one of
//! a lone Hexsnap gives the focus back to the window it was launched from.
//! A close of a window exporting a recording asks in its status bar whether
//! to stop the export, which ends with its partial deleted. A quit the
//! person asked for walks the editors (`walk`): an output under way ends
//! first, then each edited or exporting editor asks in turn ("Stop exporting
//! and quit?"), Cancel or Keep exporting on the one asking stopping the quit;
//! the rest then close at once, each follow drawn whole as the quit starts.
//! A forced end (Setup's) writes nothing of them: no file, no history entry,
//! no clipboard image and no `[editor]`.

// Submodules.
mod walk;

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::video::VideoEditing;
use super::{EditorInstance, SnapEditors};
use crate::config::EditorState;
use crate::platform::{SystemCommand, WindowHandle, return_focus};
use crate::ui::EditorOutcome;

pub(super) use walk::QuitWalk;
use walk::{Standing, WalkStep, cancels_walk, walk_from, walk_on};

/// What a close asked of one editor does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CloseStep {
    /// An output is under way: the close is asked again once it ends.
    Defer,
    /// The band or the question shows already: nothing changes.
    Ignore,
    /// It holds edits: the band asks.
    Ask,
    /// It exports a recording: the status bar asks whether to stop.
    Stop,
    Close,
}

/// What a close does to an editor with an output `busy`, a recording being
/// `exporting`, its band or question `asking`, holding `edits` not
/// discarded.
fn close_step(busy: bool, exporting: bool, asking: bool, edits: bool) -> CloseStep {
    match (exporting, busy, asking, edits) {
        (true, _, true, _) => CloseStep::Ignore,
        (true, ..) => CloseStep::Stop,
        (false, true, ..) => CloseStep::Defer,
        (false, false, true, _) => CloseStep::Ignore,
        (false, false, false, true) => CloseStep::Ask,
        (false, false, false, false) => CloseStep::Close,
    }
}

/// Whether a quit would lose an editor's work: edits not written, or an
/// export under way.
fn loses_on_quit(edits: bool, exporting: bool) -> bool {
    edits || exporting
}

/// What `[editor]` takes as the editors in `closed` go: the last one's
/// choices, once, unless the end was forced and `remember` is off.
fn kept_at_close(closed: &[EditorState], remember: bool) -> Option<EditorState> {
    closed.last().copied().filter(|_| remember)
}

impl EditorInstance {
    /// Whether it holds edits a close would lose, unless discarded.
    fn holds_edits(&self) -> bool {
        !self.discarded && self.view.holds_edits(&self.document)
    }

    /// Whether it exports a recording.
    fn exports(&self) -> bool {
        self.video.as_ref().is_some_and(VideoEditing::exports_running)
    }
}

impl SnapEditors {
    /// Whether an open editor holds edits not written or copied, or exports
    /// a recording: Setup says they are lost.
    pub(in crate::app::state) fn holds_unsaved(&self) -> bool {
        self.open.iter().any(|editor| loses_on_quit(editor.holds_edits(), editor.exports()))
    }

    /// Whether a close of the editor `window` shows a question first.
    pub(in crate::app::state) fn asks_before_closing(&self, window: WindowHandle) -> bool {
        let asks = |editor: &EditorInstance| editor.view.is_typing() || loses_on_quit(editor.holds_edits(), editor.exports());
        self.find(window).is_some_and(asks)
    }

    /// Each open editor, as the walk reads it.
    fn standing(&self) -> Vec<Standing> {
        let stand = |editor: &EditorInstance| Standing {
            window: editor.handle,
            edited: editor.holds_edits(),
            busy: self.holds_output(editor.handle),
            exporting: editor.exports(),
            asking: editor.view.asks_close() || editor.view.asks_stop(),
        };
        self.open.iter().map(stand).collect()
    }
}

impl AppState {
    /// Close the editor `window` is, and only it, asking first while it
    /// holds edits; its button goes, and a pick it asked for no longer
    /// comes to it.
    pub(in crate::app::state) fn close_snap_editor(&mut self, window: WindowHandle) {
        let busy = self.snap_editors.holds_output(window);
        let quitting = self.snap_editors.walk.is_some();
        if !busy {
            self.settle_editor(window);
        }
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return self.follow_quit_walk();
        };
        let asking = editor.view.asks_close() || editor.view.asks_stop();
        match close_step(busy, editor.exports(), asking, editor.holds_edits()) {
            CloseStep::Defer => return editor.close_after = true,
            CloseStep::Ignore => return,
            CloseStep::Ask => {
                editor.view.ask_close();
                self.drop_editor_tip();
                return self.bring_editor_forward(window);
            }
            CloseStep::Stop => {
                editor.view.ask_stop_export(quitting, Instant::now());
                self.drop_editor_tip();
                return self.bring_editor_forward(window);
            }
            CloseStep::Close => {}
        }
        if !editor.discarded && self.follow_clipboard_closing(window) {
            return;
        }
        self.drop_editor_tip();
        if let Some(state) = self.let_editor_go(window) {
            self.keep_editor_state(state);
        }
        if self.role.is_module() && self.snap_editors.open.is_empty() {
            self.screen_tool.launch_return.take().into_iter().for_each(return_focus);
        }
        self.refresh_window_lists();
        self.follow_quit_walk();
    }

    /// Commit the open text box of the editor `window`, so a close counts
    /// its text as an edit.
    fn settle_editor(&mut self, window: WindowHandle) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        if editor.discarded || !editor.view.is_typing() {
            return;
        }
        let measure = self.render_device.text_core().measure_context();
        editor.view.settle_for_close(&mut editor.document, &measure);
        window.invalidate_all();
        self.follow_text_caret(window, false);
    }

    /// Show the editor `window` in front, its band drawn; refused the
    /// foreground, its button asks for attention.
    fn bring_editor_forward(&mut self, window: WindowHandle) {
        window.invalidate_all();
        if window.is_minimized() {
            window.show_normal();
        }
        if !window.request_foreground() {
            self.snap_editors.find_mut(window).into_iter().for_each(|editor| editor.refused = true);
            self.refresh_window_lists();
        }
    }

    /// The editor `window` goes: its caret, its still on the device, then
    /// its surface before its window. What it closed with, when it was open.
    fn let_editor_go(&mut self, window: WindowHandle) -> Option<EditorState> {
        self.snap_editors.picking = self.snap_editors.picking.filter(|picking| *picking != window);
        window.place_system_caret(None);
        let index = self.snap_editors.open.iter().position(|editor| editor.handle == window)?;
        let editor = self.snap_editors.open.remove(index);
        self.render_device.release_big_image(EditorInstance::key_of(editor.serial));
        Some(editor.view.remembered())
    }

    /// The band answered `outcome` on the editor `window`: Discard closes it
    /// with nothing written, Cancel keeps it and stops a quit asking of it.
    pub(super) fn answer_close(&mut self, window: WindowHandle, outcome: EditorOutcome) {
        match outcome {
            EditorOutcome::Discard => {
                // Stop on the question of an export: it ends, its partial gone.
                if let Some(editor) = self.snap_editors.find_mut(window) {
                    editor.discarded = true;
                    editor.video.iter_mut().for_each(VideoEditing::stop_export);
                    editor.view.end_export();
                }
                window.post_system_command(SystemCommand::Close);
            }
            EditorOutcome::StayOpen if cancels_walk(self.snap_editors.walk, window) => self.snap_editors.walk = None,
            _ => {}
        }
    }

    /// A quit the person asked for: whether the editors hold it, an output
    /// still to end or an edited editor to answer, the next one asking. Open
    /// text boxes are committed first.
    pub(in crate::app::state) fn editors_hold_quit(&mut self) -> bool {
        let open = self.snap_editors.open.iter().map(|editor| editor.handle);
        let idle: Vec<WindowHandle> = open.filter(|window| !self.snap_editors.holds_output(*window)).collect();
        idle.into_iter().for_each(|window| self.settle_editor(window));
        match walk_from(&self.snap_editors.standing()) {
            WalkStep::Wait(walk) => self.snap_editors.walk = Some(walk),
            WalkStep::Ask(window) => {
                self.snap_editors.walk = Some(QuitWalk::Asking(window));
                self.close_snap_editor(window);
            }
            WalkStep::Go | WalkStep::Cancel => self.snap_editors.walk = None,
        }
        self.snap_editors.walk.is_some()
    }

    /// Move a quit waiting on the editors on, after an answer, an output
    /// or a close.
    pub(super) fn follow_quit_walk(&mut self) {
        let Some(walk) = self.snap_editors.walk else {
            return;
        };
        match walk_on(walk, &self.snap_editors.standing()) {
            WalkStep::Wait(walk) => self.snap_editors.walk = Some(walk),
            WalkStep::Cancel => self.snap_editors.walk = None,
            WalkStep::Go | WalkStep::Ask(_) => {
                self.snap_editors.walk = None;
                self.quit_hexway();
            }
        }
    }

    /// Close every editor as quitting begins, each answered already: the
    /// clipboard follows each last edit, and `[editor]` is written once. A
    /// quit Setup asked for writes nothing of them.
    pub(in crate::app::state) fn close_snap_editors(&mut self) {
        if self.screen_tool.setup_asked().is_some() {
            return self.drop_snap_editors();
        }
        self.snap_editors.walk = None;
        let windows: Vec<(WindowHandle, bool)> = self.snap_editors.open.iter().map(|editor| (editor.handle, editor.discarded)).collect();
        for (window, discarded) in &windows {
            if !discarded {
                self.follow_clipboard_quitting(*window);
            }
        }
        self.let_editors_go(windows.into_iter().map(|(window, _)| window).collect(), true);
    }

    /// Close every editor for a forced end: no save, history entry,
    /// clipboard image or `[editor]` follows, and what was handed on is
    /// dropped.
    pub(in crate::app::state) fn drop_snap_editors(&mut self) {
        self.snap_editors.walk = None;
        self.snap_editors.forget_writes();
        let windows = self.snap_editors.open.iter().map(|editor| editor.handle).collect();
        self.let_editors_go(windows, false);
    }

    /// Each editor in `windows` goes; with `remember`, the last one's
    /// choices are written.
    fn let_editors_go(&mut self, windows: Vec<WindowHandle>, remember: bool) {
        if windows.is_empty() {
            return;
        }
        self.drop_editor_tip();
        let closed: Vec<EditorState> = windows.into_iter().filter_map(|window| self.let_editor_go(window)).collect();
        kept_at_close(&closed, remember).into_iter().for_each(|state| self.keep_editor_state(state));
        self.refresh_window_lists();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CloseStep, close_step, kept_at_close, loses_on_quit};
    use crate::config::scratch::ScratchDirectory;
    use crate::config::{EditorChange, EditorInk, EditorState, HexColour, save_editor_state};

    #[test]
    fn a_close_during_an_output_waits_for_it_and_a_held_close_changes_nothing() {
        assert_eq!(close_step(true, false, false, true), CloseStep::Defer, "asked again once the output ends");
        assert_eq!(close_step(true, false, false, false), CloseStep::Defer);
        assert_eq!(close_step(false, false, true, true), CloseStep::Ignore, "the band shows already");
        assert_eq!(close_step(false, false, false, true), CloseStep::Ask, "edits, a text box or a crop draft among them");
        assert_eq!(close_step(false, false, false, false), CloseStep::Close, "untouched or discarded");
    }

    #[test]
    fn a_close_during_an_export_asks_whether_to_stop_with_or_without_edits_and_asked_again_changes_nothing() {
        assert_eq!(close_step(false, true, false, false), CloseStep::Stop, "the export asks, edited or not");
        assert_eq!(close_step(false, true, false, true), CloseStep::Stop);
        assert_eq!(close_step(false, true, true, true), CloseStep::Ignore, "the question shows already");
    }

    #[test]
    fn a_quit_loses_what_is_not_written_and_an_export_under_way() {
        assert!(loses_on_quit(true, false), "edits not written: bit 64");
        assert!(loses_on_quit(false, true), "an export: bit 64");
        assert!(loses_on_quit(true, true));
        assert!(!loses_on_quit(false, false), "written or untouched: the bit goes");
    }

    #[test]
    fn a_forced_drop_leaves_the_state_file_untouched_and_a_quit_writes_the_last_choices_once() {
        let scratch = ScratchDirectory::new("snap_editor_forced_state");
        let path = scratch.path.join("state.ini");
        save_editor_state(&path, EditorChange::Remember(EditorState::default())).expect("saved");
        let before = std::fs::read(&path).expect("written");
        let custom = EditorState { ink: EditorInk::Custom, custom_ink: HexColour::parse("#3CC4D8"), ..EditorState::default() };
        let closed = [EditorState::default(), custom];
        if let Some(state) = kept_at_close(&closed, false) {
            save_editor_state(&path, EditorChange::Remember(state)).expect("saved");
        }
        assert_eq!(std::fs::read(&path).expect("read"), before, "a forced end writes nothing");
        let kept = kept_at_close(&closed, true);
        assert_eq!(kept, Some(custom), "the last editor's choices, custom ink and all");
        if let Some(state) = kept {
            save_editor_state(&path, EditorChange::Remember(state)).expect("saved");
        }
        let text = std::fs::read_to_string(&path).expect("read");
        assert_eq!(text.matches("[editor]").count(), 1, "one section");
        assert!(text.to_ascii_lowercase().contains("3cc4d8"), "the custom ink is kept: {text}");
    }
}
