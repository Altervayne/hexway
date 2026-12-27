//! Reading the modules' history back, asked by the views that list it as
//! they open and as the window comes forward, and once as Hexway starts, for
//! the newest entry the History element's dot goes by: the UI thread only sends the
//! request (the entries on screen, the colour history's size) and takes the
//! answers when the work-results signal comes. An answer's moved files go
//! to the writer, once each, so the next fold keeps their new place, and a
//! file newly found missing or changed has the writer delete its
//! thumbnails. A
//! reader that cannot start or has stopped is said once, and a new one is
//! started at the next ask.

// -- Crate Imports --
use super::super::AppState;
use super::ModuleHistoryApp;
use super::pip::newest_entry;
use crate::app::module_history::{ModuleHistoryReader, ReadRequest, ReadSources, WriterCommand};
use crate::app::workers::WorkerSpawnError;
use crate::config::ModuleSet;
use crate::config::module_history::{BurnEvent, EntryId};
use crate::platform::{SystemEvent, WorkerPoster};
use crate::ui::Page;

impl AppState {
    /// Ask for the history as the stores hold it now, with the files of
    /// `shown`, the entries on screen, checked.
    pub(in crate::app::state) fn read_module_history(&mut self, shown: Vec<EntryId>) {
        let colour_size = self.settings_app.hexpick.settings().picker.history_size;
        let poster = self.host.handle().worker_poster();
        self.module_history.ask(ReadRequest { shown, colour_size }, poster);
    }

    /// The bytes and the count of the clipboard-only images, once the
    /// history has been read.
    pub(in crate::app::state) fn clipboard_space(&self) -> Option<(u64, usize)> {
        self.module_history.known.clipboard_space()
    }

    /// Ask the reader for the space the clipboard-only images take as the
    /// Modules page or Hexsnap's, whose History group says it, comes into
    /// view.
    pub(in crate::app::state) fn follow_history_space_page(&mut self) {
        let page = self.settings_app.instance.as_ref().map(|instance| instance.view.page_shown());
        if self.module_history.page_came_into_view(matches!(page, Some(Page::Modules | Page::Hexsnap))) {
            self.read_module_history(Vec::new());
        }
    }

    /// Take the reader's answers, then the thumbnail worker's, and have the
    /// History panel, the history window and the settings page that says the
    /// space used show what they changed.
    pub(in crate::app::state) fn drain_module_history(&mut self) {
        let space = self.clipboard_space();
        let history = &mut self.module_history;
        let answers = history.reader.as_ref().map(ModuleHistoryReader::answers).unwrap_or_default();
        let read = !answers.is_empty();
        for answer in answers {
            let listed = answer.feed.is_some();
            for (id, file) in &answer.moved {
                history.send(WriterCommand::Moved(id.clone(), file.clone()));
            }
            for (id, state) in history.known.take(answer) {
                let rev = history.known.thumb_rev(&id);
                history.send(WriterCommand::Burn(id, BurnEvent::Checked { state, rev }));
            }
            // From the list as it shows: a removed entry the stores still hold never lights the dot.
            if let Some(newest) = history.known.feed().filter(|_| listed).and_then(|feed| newest_entry(feed)) {
                history.pip.learn(newest);
            }
        }
        if read && self.clipboard_space() != space {
            self.refresh_settings_window();
        }
        let pictured = self.drain_history_thumbs();
        self.drain_still_copies();
        self.drain_history_removals();
        if !self.role.is_module() {
            self.show_history_pip();
        }
        if read || pictured {
            self.refresh_history_panel(pictured);
            self.refresh_modules_window(pictured);
        }
    }
}

impl ModuleHistoryApp {
    /// This history, listing what the modules `added` made and nothing of
    /// the others, whose stores stay as they are.
    pub(in crate::app::state) fn listing(mut self, added: ModuleSet) -> ModuleHistoryApp {
        self.known.leave_out(added.others());
        self
    }

    /// Whether a page with history rows just came into view (`shown` now,
    /// not at the last look).
    fn page_came_into_view(&mut self, shown: bool) -> bool {
        let came = shown && !self.space_page_shown;
        self.space_page_shown = shown;
        came
    }

    /// Hand `request` to the reader, started first if it does not run; its
    /// answers are signalled through `poster`.
    fn ask(&mut self, request: ReadRequest, poster: WorkerPoster) {
        if self.reader.is_none() {
            self.reader = self.start_reader(poster);
        }
        if self.reader.as_ref().is_some_and(|reader| !reader.ask(request)) {
            self.say_reader_lost(None);
            self.reader = None;
        }
    }

    fn start_reader(&mut self, poster: WorkerPoster) -> Option<ModuleHistoryReader> {
        let sources = ReadSources { stores: self.folders.clone()?, colours: self.colour_history.clone() };
        let notify = move || {
            if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                eprintln!("hexway: the modules' history could not be reported: {error}");
            }
        };
        match ModuleHistoryReader::spawn(sources, self.reader_hands, notify) {
            Ok(reader) => Some(reader),
            Err(error) => {
                self.say_reader_lost(Some(error));
                None
            }
        }
    }

    /// Say once that the reader could not start, with why, or stopped.
    fn say_reader_lost(&mut self, refused: Option<WorkerSpawnError>) {
        if std::mem::replace(&mut self.said.reader_lost, true) {
            return;
        }
        match refused {
            Some(error) => eprintln!("hexway: {error}; the modules' history is read again at the next look"),
            None => eprintln!("hexway: the modules' history reader stopped; a new one starts at the next look"),
        }
    }
}
