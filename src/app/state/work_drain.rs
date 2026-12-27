//! What the workers and the clipboard leave for the UI thread: the drain of
//! every worker's results, and the clipboard work of Start's, the settings
//! window's and the window list surface's fields and of a Hexsnap editor's
//! text box. Opening the clipboard can
//! send messages to the program that owns it, so copying and reading run
//! outside every handler, and what a paste read comes back through the
//! work-results signal to the surface that asked (`start_input` hands it
//! over, if still open).

// -- Crate Imports --
use super::AppState;
use super::start_input::PasteTarget;
use crate::platform::{SystemEvent, WindowHandle, copy_text, paste_text};

impl AppState {
    /// Take everything the workers and the clipboard left for the UI thread.
    pub(super) fn drain_work_results(&mut self) {
        // A quit asked while a dialog's own loop ran is asked again once that
        // loop has ended, and nothing the dialog picked is used; a recording
        // finishing its file, and a still its save, is heard until it is
        // done, in a module's own program too.
        if self.runs.quit_asked || self.screen_tool.quitting() {
            return self.exit_after_recordings();
        }
        self.drain_launcher_outcomes();
        self.drain_app_lists();
        self.drain_icons();
        self.drain_picked();
        self.drain_picked_path();
        self.drain_shelf_files();
        self.drain_setup_workers();
        self.drain_screen_grabs();
        self.drain_snap_edits();
        self.drain_video_exports();
        self.drain_entry_edits();
        self.drain_window_facts();
        self.drain_jump_lists();
        self.drain_app_menus();
        self.drain_arranger();
        self.drain_agenda();
        self.drain_module_history();
        self.drain_hexboard_store();
        self.drain_update_work();
        self.deliver_pasted_text();
    }

    /// Put `text` on the clipboard, owned by `owner`, outside the handler.
    pub(super) fn copy_to_clipboard(&self, owner: WindowHandle, text: String) {
        let scheduled = self.host.handle().run_outside_handler(move || {
            if let Err(error) = copy_text(owner, &text) {
                eprintln!("hexway: the text could not be copied: {error}");
            }
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the text could not be copied: {error}");
        }
    }

    /// Read the clipboard outside the handler for `target`'s field.
    pub(super) fn paste_from_clipboard(&mut self, owner: WindowHandle, target: PasteTarget) {
        let slot = std::rc::Rc::clone(&self.pasted_text);
        let poster = self.host.handle().worker_poster();
        let scheduled = self.host.handle().run_outside_handler(move || {
            if let Some(text) = paste_text(owner) {
                *slot.borrow_mut() = Some((target, text));
                let _ = poster.post_signal(SystemEvent::WorkResultsReady);
            }
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the clipboard could not be read: {error}");
        }
    }
}
