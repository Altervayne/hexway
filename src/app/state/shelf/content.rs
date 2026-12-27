//! What is on the shelf, as it shows: the record (`saving` holds it), what a
//! look at each file found, and the icons of those that are there. The looks
//! run on the reads worker, for a while at most, and never touch a network
//! path: a file nothing answered for is shown as it is on the shelf, with no
//! icon.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::super::AppState;
use super::super::calendar::local_moment;
use super::super::imagery::Priority;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use super::saving::Kept;
use crate::app::shelf_copies::LARGEST_COPY;
use crate::config::{MOST_SHELF_FILES, ShelfFile, Taken, default_shelf_path};
use crate::locale::Catalog;
use crate::platform::{PathPresence, SeenFile};
use crate::render::DpiScale;
use crate::ui::copy::{
    SHELF_CLEARED, SHELF_FILES_ONLY, SHELF_FULL, SHELF_NOT_COPIED, SHELF_NOT_DROPPED, SHELF_NOT_KEPT, SHELF_NOT_READ, SHELF_NOT_SAVED,
    SHELF_REMOVED, SHELF_TEMPORARY, SHELF_TOO_LARGE, SHELF_UNREAD, without_marks,
};
use crate::ui::file_size_words;
use crate::ui::{CardNotice, IconOf, ShelfContent, ShelfFacts, ShelfSlot, ShelfSummary, shelf_detail};

/// The imagery job key the looks at the shelf's files travel under.
const SHELF_LOOKS: u64 = 5;

/// What the card says just happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Notice {
    Cleared,
    Removed,
    FilesOnly,
    Full,
    NotKept,
    NotDropped,
    NotRead,
    NotSaved,
    /// A folder that was dropped lies where files are deleted later.
    Temporary,
    /// No copy of so many such files was kept: it could not be made, or the
    /// file is larger than any that is copied.
    NotCopied(usize),
    TooLarge,
    /// The shelf's file could not be read yet.
    Unread,
}

impl Notice {
    /// What to say of paths put on the shelf, when some were not.
    pub(super) fn of(taken: Taken) -> Option<Notice> {
        match taken {
            Taken { over: 1.., .. } => Some(Notice::Full),
            Taken { refused: 1.., .. } => Some(Notice::NotKept),
            _ => None,
        }
    }

    fn words(self, undo: bool, catalog: &Catalog) -> CardNotice {
        let text = match self {
            Notice::Cleared => catalog.text(SHELF_CLEARED),
            Notice::Removed => catalog.text(SHELF_REMOVED),
            Notice::FilesOnly => catalog.text(SHELF_FILES_ONLY),
            Notice::NotKept => catalog.text(SHELF_NOT_KEPT),
            Notice::NotDropped => catalog.text(SHELF_NOT_DROPPED),
            Notice::NotRead => catalog.text(SHELF_NOT_READ),
            Notice::NotSaved => catalog.text(SHELF_NOT_SAVED),
            Notice::Temporary => catalog.text(SHELF_TEMPORARY),
            Notice::Unread => catalog.text(SHELF_UNREAD),
            Notice::NotCopied(files) => return CardNotice { text: catalog.count(SHELF_NOT_COPIED, files, []), undo: false },
            Notice::TooLarge => return CardNotice { text: catalog.fill(SHELF_TOO_LARGE, [&file_size_words(LARGEST_COPY, catalog)]), undo: false },
            Notice::Full => return CardNotice { text: catalog.fill(SHELF_FULL, [&MOST_SHELF_FILES.to_string()]), undo: false },
        };
        CardNotice { text: text.to_owned(), undo: undo && matches!(self, Notice::Cleared | Notice::Removed | Notice::NotSaved) }
    }
}

/// What a file is called on the shelf.
pub(super) fn shown_name(path: &Path) -> String {
    without_marks(&path.file_name().unwrap_or(path.as_os_str()).to_string_lossy())
}

/// The slot of `file` at `clock`, `seen` being what a look at it found.
pub(super) fn slot_of(file: &ShelfFile, seen: Option<SeenFile>, clock: (i64, i64), catalog: &Catalog) -> ShelfSlot {
    let presence = seen.map_or(PathPresence::Unknown, |seen| seen.presence);
    let facts = ShelfFacts {
        bytes: seen.and_then(|seen| seen.bytes),
        added: file.added,
        missing: presence == PathPresence::Missing,
        drive_absent: presence == PathPresence::DriveUnavailable,
    };
    let answers = matches!(presence, PathPresence::Present | PathPresence::Folder);
    ShelfSlot {
        name: shown_name(&file.path),
        detail: shelf_detail(facts, clock, catalog),
        gone: facts.missing || facts.drive_absent,
        away: false,
        folder: presence == PathPresence::Folder,
        icon: answers.then(|| IconOf::Path(file.path.to_string_lossy().into_owned())),
    }
}

impl super::ShelfSide {
    /// The record, read the first time it is asked for.
    pub(super) fn kept(&mut self) -> &mut Kept {
        self.kept.get_or_insert_with(|| Kept::open(default_shelf_path()))
    }

    pub(super) fn summary(&mut self) -> ShelfSummary {
        let kept = self.kept();
        let mut files = kept.record.files();
        let latest = files.next().map(|file| shown_name(&file.path));
        ShelfSummary { files: files.count() + usize::from(latest.is_some()), latest: latest.unwrap_or_default(), unread: kept.unread }
    }

    /// The path of the file at `index`, the latest first.
    pub(super) fn path_at(&mut self, index: usize) -> Option<PathBuf> {
        self.kept().record.files().nth(index).map(|file| file.path.clone())
    }

    /// The paths of the first `count` files, the latest first.
    pub(super) fn first_paths(&mut self, count: usize) -> Vec<PathBuf> {
        self.kept().record.files().take(count).map(|file| file.path.clone()).collect()
    }

    /// The path of every file, the latest first.
    pub(super) fn paths(&mut self) -> Vec<PathBuf> {
        self.kept().record.files().map(|file| file.path.clone()).collect()
    }

    fn content(&mut self, clock: (i64, i64), catalog: &Catalog) -> ShelfContent {
        let unread = self.kept().unread.then_some(Notice::Unread);
        let notice = self.notice.or(self.copying.notice()).or(unread).map(|notice| notice.words(self.taken_off.is_some(), catalog));
        let record = &self.kept().record;
        let files: Vec<ShelfFile> = record.files().cloned().collect();
        let seen = |path: &Path| self.seen.iter().filter(|_| !self.copying.is(path)).find(|(looked, _)| looked == path).map(|(_, seen)| *seen);
        let slot = |file: &ShelfFile| ShelfSlot { away: self.dragged.is(&file.path), ..slot_of(file, seen(&file.path), clock, catalog) };
        ShelfContent { slots: files.iter().map(slot).collect(), notice }
    }

    /// The card closed: what it said is over. An undo goes with it, unless the
    /// shelf is left with nothing but that.
    pub(super) fn close_notice(&mut self) {
        let empty = self.kept().record.files().next().is_none();
        if self.notice.is_none() {
            self.copying.notice().into_iter().for_each(|said| self.copying.said(said));
        }
        if !(empty && self.taken_off.is_some()) {
            self.notice = None;
            self.end_undo();
        }
    }

    /// What was taken off last cannot be brought back any more.
    pub(super) fn end_undo(&mut self) {
        self.copying.let_go(self.taken_off.take());
    }
}

/// The second now since 1970 UTC, and the local time's offset from it.
pub(super) fn clock_now() -> (i64, i64) {
    let utc = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64);
    (utc, local_moment().map_or(0, |(_, offset)| offset))
}

impl AppState {
    /// What the card shows now.
    pub(super) fn shelf_content(&mut self) -> ShelfContent {
        let catalog = self.catalog();
        self.shelf.content(clock_now(), catalog)
    }

    /// Say what the shelf holds now, on the notch and on its open card.
    pub(super) fn show_shelf(&mut self) {
        let catalog = self.catalog();
        let summary = self.shelf.summary();
        let open = self.shelf.notch.as_ref().is_some_and(|instance| instance.notch.is_open());
        let content = open.then(|| self.shelf_content());
        let Some(instance) = self.shelf.notch.as_mut() else {
            return;
        };
        let measure = self.render_device.text_core().measure_context();
        instance.notch.say(&summary, catalog, &measure);
        if let Some(content) = content {
            instance.notch.show(&content, (catalog, &measure), Instant::now());
        }
        self.draw_notch_now();
        self.request_shelf_icons();
    }

    /// Ask what became of each file on the shelf, and first, as no disk holds
    /// that up, what Windows says of their endings.
    pub(super) fn look_at_shelf(&mut self) {
        let paths = self.shelf.paths();
        if paths.is_empty() {
            return;
        }
        self.ask_endings(&paths);
        let job = ImageryJob { key: SHELF_LOOKS, work: ImageryWork::LookAtFiles { paths } };
        if !self.workers.imagery.as_mut().is_some_and(|imagery| imagery.ask(job, Priority::InView)) {
            eprintln!("hexway: the reads worker is not running; no file on the shelf is looked at");
        }
    }

    /// Take what a look at the shelf's files found.
    pub(in crate::app::state) fn shelf_looked_at(&mut self, seen: Vec<(PathBuf, SeenFile)>) {
        self.shelf.seen = seen;
        if self.shelf_card_open() {
            self.show_shelf();
        }
    }

    pub(super) fn request_shelf_icons(&mut self) {
        let wanted = self.shelf.notch.as_ref().map(|instance| instance.notch.icon_requests(DpiScale::from_dots_per_inch(instance.dpi)));
        if let Some(wanted) = wanted.filter(|wanted| !wanted.is_empty()) {
            self.request_icons(wanted);
        }
    }

    /// The pictures under `settled` landed, or never will: draw the open card
    /// again when it shows one of them.
    pub(in crate::app::state) fn shelf_pictures_settled(&mut self, settled: &[u64]) {
        let shown = self.shelf.notch.as_ref().is_some_and(|instance| {
            instance.notch.draws_any(settled, DpiScale::from_dots_per_inch(instance.dpi))
        });
        if shown {
            self.draw_notch_now();
        }
    }
}
