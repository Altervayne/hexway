//! What the recorders report, taken on the UI thread without ever waiting
//! for their threads: the run's first frame starts the time on the bar and
//! its last outcome ends it and shows the chip, by the recorded screen's
//! bar; a recorder let go of finishes alone and says its last outcome when
//! it comes, and is dropped once its thread is done. A saved video's chip
//! keeps its path for Open, Show in folder and Copy file, which puts the
//! file on the clipboard as a file, outside every handler.

// -- Std Imports --
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::super::AppState;
use super::run::Recorder;
use crate::platform::{ScreenRectangle, SystemEvent, copy_file};
use crate::ui::{RecordEnd, record_chip_face};

/// How long the chip after a recording stays.
const VIDEO_STAY: Duration = Duration::from_secs(10);

impl AppState {
    /// Take what the recorders reported since the last look.
    pub(in crate::app::state::screen_tool) fn drain_recording(&mut self) {
        self.say_file_copy();
        self.drain_recovery();
        self.drain_sound_offer();
        if let Some(news) = self.screen_tool.recording.as_mut().map(|recording| recording.run.drain(Instant::now())) {
            self.record_news(news);
        }
        let mut said = Vec::new();
        for finishing in &mut self.screen_tool.finishing {
            if let Some((end, path)) = finishing.drain() {
                said.push((end, path, finishing.screen));
            }
        }
        self.screen_tool.finishing.retain_mut(|finishing| !(finishing.said && finishing.recorder.finished()));
        for (end, path, screen) in said {
            self.say_recording_end(end, path, screen);
        }
        self.sync_recording_marks();
    }

    /// Say `end` on the chip by `screen`, replacing what it showed.
    pub(in crate::app::state::screen_tool) fn say_record_end(&mut self, end: RecordEnd, screen: ScreenRectangle) {
        self.hide_snap_chip();
        let face = record_chip_face(&end, self.catalog());
        let card = matches!(
            end,
            RecordEnd::Saved { .. }
                | RecordEnd::NotSaved { kept: Some(_) }
                | RecordEnd::NotDiscarded { kept: Some(_) }
                | RecordEnd::Interrupted { .. }
        );
        self.show_snap_chip(face, screen, false);
        if card {
            self.hold_snap_chip_for(VIDEO_STAY);
        }
    }

    /// The chip's Copy file: the recording at `path` goes on the clipboard
    /// as a file, outside every handler; a refusal is said once known.
    pub(in crate::app::state::screen_tool) fn copy_recorded_file(&mut self, path: PathBuf) {
        let owner = self.host.handle();
        let poster = owner.worker_poster();
        let slot = Rc::clone(&self.screen_tool.snap_chip.file_copied);
        let scheduled = owner.run_outside_handler(move || {
            let copied = copy_file(owner, &path);
            if let Err(failure) = &copied {
                eprintln!("hexway: the recording's file was not copied: {failure}");
            }
            slot.set(Some(copied.is_ok()));
            let _ = poster.post_signal(SystemEvent::WorkResultsReady);
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the recording's file could not be copied: {error}");
            self.screen_tool.snap_chip.file_copied.set(Some(false));
        }
    }

    /// A file copy that failed is said on the chip.
    fn say_file_copy(&mut self) {
        if self.screen_tool.snap_chip.file_copied.take() != Some(false) {
            return;
        }
        if let Some(screen) = self.screen_tool.snap_chip.screen {
            self.say_record_end(RecordEnd::FileNotCopied, screen);
        }
    }
}
