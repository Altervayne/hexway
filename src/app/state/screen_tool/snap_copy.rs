//! A capture's way out of the UI thread: the pending capture's image and PNG
//! go on the clipboard outside every handler, and the snap output worker,
//! started on first use, takes the encoding, the save and the other work
//! asked of it, what an editor closed with among it.

// -- Crate Imports --
use super::super::AppState;
use super::snap_output::{SnapOutput, SnapRequest, SnapWork};
use crate::config::{EditorChange, EditorState};
use crate::platform::{CopyFailure, SystemEvent, copy_image, copy_image_unlisted};

impl AppState {
    /// Hand `request` to the snap output worker, started on first use.
    /// Returns whether it took it.
    pub(super) fn ask_snap_output(&mut self, request: SnapRequest) -> bool {
        if self.screen_tool.snap_output.is_none() {
            match SnapOutput::spawn(self.host.handle().worker_poster()) {
                Ok(worker) => self.screen_tool.snap_output = Some(worker),
                Err(error) => eprintln!("hexway: {error}"),
            }
        }
        let taken = self.screen_tool.snap_output.as_ref().is_some_and(|worker| worker.request(request));
        if !taken {
            eprintln!("hexway: the snap output worker stopped, so the capture is not copied or saved");
            self.screen_tool.snap_output = None;
            // Its queued jobs went with it: no history thumbnail waits for them.
            self.drop_history_masters();
        }
        taken
    }

    /// Write what an editor closed with, `state`, to the `[editor]` section
    /// of Hexsnap's state, off this thread; the next editor opens armed so.
    pub(in crate::app::state) fn keep_editor_state(&mut self, state: EditorState) {
        if self.ask_snap_output(SnapRequest { serial: 0, work: SnapWork::Editor(EditorChange::Remember(state)) }) {
            self.screen_tool.snap_state_writes += 1;
        }
    }

    /// Write, off this thread, that the one-time line naming the setting was
    /// shown, to the `[editor]` section of Hexsnap's state.
    pub(in crate::app::state) fn keep_editor_introduced(&mut self) {
        if self.ask_snap_output(SnapRequest { serial: 0, work: SnapWork::Editor(EditorChange::Introduced) }) {
            self.screen_tool.snap_state_writes += 1;
        }
    }

    /// Put the pending capture's image and `png` on the clipboard, outside
    /// every handler; the answer comes back by the work signal. With an
    /// editor open on it, it stays out of the clipboard history, and the
    /// editor learns that the clipboard holds it.
    pub(super) fn copy_capture(&mut self, png: std::sync::Arc<[u8]>) {
        let Some((serial, image)) = self.screen_tool.snap_pending.as_mut().and_then(|pending| Some((pending.serial, pending.image.take()?))) else {
            return;
        };
        let owner = self.host.handle();
        let poster = owner.worker_poster();
        let slot = std::rc::Rc::clone(&self.screen_tool.snap_copied);
        let follower = self.snap_editors.capture_follower(serial);
        let scheduled = owner.run_outside_handler(move || {
            let copied = match &follower {
                Some(_) => copy_image_unlisted(owner, &image, &png),
                None => copy_image(owner, &image, &png),
            };
            match (&copied, &follower) {
                (Err(failure), _) => eprintln!("hexway: the capture was not copied: {failure}"),
                (Ok(()), Some(follower)) => follower.copied(),
                (Ok(()), None) => {}
            }
            slot.set(Some((serial, copied)));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the capture could not be copied: {error}");
            self.screen_tool.snap_copied.set(Some((serial, Err(CopyFailure::Failed(0)))));
        }
    }
}
