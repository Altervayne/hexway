//! What the application gives the panel, and what the panel asks for: the
//! list, whether previews are hidden, the content of the item chosen and the
//! pictures, each under a key made from the item's id.

// -- Std Imports --
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use super::acts::Acts;
use super::head_lines::BoardPaused;
use super::lines::item_of;
use super::{BoardPanel, Fitted};
use crate::calendar::CivilDate;
use crate::hexboard::{Kind, Listed};
use crate::locale::Catalog;
use crate::ui::copy::{BOARD_PAUSED, BOARD_PAUSED_UNTIL};
use crate::ui::start::Arming;
use crate::ui::status::{PanelOutcome, time_text};

/// How many ticks the list may be on its way before the panel says so.
const WAIT_TICKS: u8 = 2;

/// What the panel shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoardPhase {
    /// The list is on its way: the head alone.
    Waiting,
    /// The person is asked: what keeping means, and the two answers.
    Welcome,
    List,
}

/// The moment ages are counted from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoardClock {
    /// UTC milliseconds since 1970.
    pub now: u64,
    /// What local time adds to UTC, in seconds.
    pub offset: i64,
}

impl BoardClock {
    /// The minute it is, for what is written to the minute.
    pub(super) fn minute(self) -> u64 {
        self.now / 60_000
    }

    /// The local time of day at `utc`, in milliseconds.
    pub(super) fn time_of(self, utc: u64) -> String {
        let seconds = i64::try_from(utc / 1000).unwrap_or(0) + self.offset;
        let minutes = seconds.rem_euclid(86_400) as u32 / 60;
        time_text(minutes / 60, minutes % 60)
    }

    /// How long recording stays paused, as a line says it.
    pub fn paused_words(self, paused: BoardPaused, catalog: &Catalog) -> String {
        match paused {
            BoardPaused::Until(moment) => catalog.fill(BOARD_PAUSED_UNTIL, [&self.time_of(moment)]),
            BoardPaused::UntilResumed => catalog.text(BOARD_PAUSED).to_owned(),
        }
    }

    /// The local day `utc`, in milliseconds, falls on.
    pub(super) fn day(self, utc: u64) -> Option<CivilDate> {
        let seconds = i64::try_from(utc / 1000).ok()? + self.offset;
        CivilDate::from_day_number(seconds.div_euclid(86_400))
    }
}

/// One file of an item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoardFile {
    pub name: String,
    pub gone: bool,
}

/// The content of the item chosen. Its `Debug` form gives sizes in place of
/// anything copied.
#[derive(Clone, PartialEq, Eq)]
pub enum BoardPreview {
    /// The start of a text, and how many lines the whole of it has.
    Text { start: String, lines: usize },
    /// The picture is on the device under `board_preview_key`.
    Image,
    /// The first files, and how many there are in all.
    Files { files: Vec<BoardFile>, count: usize },
    /// It could not be read.
    Nothing,
}

impl std::fmt::Debug for BoardPreview {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BoardPreview::Text { start, lines } => write!(formatter, "text({} bytes, {lines} lines)", start.len()),
            BoardPreview::Image => formatter.write_str("image"),
            BoardPreview::Files { count, .. } => write!(formatter, "files({count})"),
            BoardPreview::Nothing => formatter.write_str("nothing"),
        }
    }
}

/// What the panel would show and does not have.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoardWants {
    /// The images in view, whose thumbnails show.
    pub thumbs: Vec<u64>,
    /// The item chosen, while its preview has not come.
    pub preview: Option<u64>,
}

/// The device's key for the thumbnail of the item `id`, and for its preview.
pub fn board_thumb_key(id: u64) -> u64 {
    picture_key(b"hexboard_thumb", id)
}

pub fn board_preview_key(id: u64) -> u64 {
    picture_key(b"hexboard_preview", id)
}

fn picture_key(space: &[u8], id: u64) -> u64 {
    let mix = |hash: u64, byte: &u8| (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
    space.iter().chain(&id.to_le_bytes()).fold(0xcbf2_9ce4_8422_2325, mix)
}

impl BoardPanel {
    /// Take the list as it is now. An Enter that waited for it picks here.
    pub fn set_listed(&mut self, listed: Arc<Listed>) -> PanelOutcome {
        if Arc::ptr_eq(&self.listed, &listed) && self.phase == BoardPhase::List {
            return PanelOutcome::redraw(false);
        }
        self.listed = listed;
        let listed = &self.listed;
        self.acts.out.retain(|id, copies| listed.get(*id).is_some_and(|item| item.copies == *copies));
        self.phase = BoardPhase::List;
        if self.preview.as_ref().is_some_and(|(id, _)| self.listed.get(*id).is_none()) {
            (self.preview, self.fitted.preview) = (None, None);
        }
        self.relist(false);
        match self.waiting.take() {
            Some(plain) => self.pick(self.selected, plain),
            None => PanelOutcome::redraw(true),
        }
    }

    /// Ask before anything is kept. Where a list was shown, or an Enter meant
    /// for one came, the button arms as a confirm's does: neither that key nor
    /// a click on what stood there agrees.
    pub fn show_welcome(&mut self) {
        let is_new = self.phase == BoardPhase::List || self.armed.is_some() || self.waiting.is_some();
        self.phase = BoardPhase::Welcome;
        (self.armed, self.waiting, self.pressed, self.hovered) = (None, None, None, None);
        let double_click = self.acts.double_click;
        self.acts = Acts::default();
        self.acts.double_click = double_click;
        self.acts.welcome = is_new.then(|| Arming::begin_under_pointer(Instant::now(), double_click));
        self.fitted = Fitted::default();
    }

    pub fn phase(&self) -> BoardPhase {
        self.phase
    }

    /// Whether rows show what they are in place of what they hold, and
    /// whether a presentation is why. Returns whether that changed.
    pub fn set_hidden(&mut self, hidden: bool, presenting: bool) -> bool {
        let presenting = hidden && presenting;
        let changed = (self.hidden, self.presenting) != (hidden, presenting);
        if changed {
            (self.hidden, self.presenting) = (hidden, presenting);
            self.revealed = None;
            self.fitted.preview = None;
            if hidden {
                self.cover();
            }
            self.lines_changed();
        }
        changed
    }

    /// The content of the item `id` was read; it is let go when the item was
    /// hidden meanwhile. Returns whether the panel changed.
    pub fn set_preview(&mut self, id: u64, preview: BoardPreview) -> bool {
        let gone = matches!(&preview, BoardPreview::Files { files, count } if files.len() == *count && files.iter().all(|file| file.gone));
        let known = if gone { self.missing.insert(id) } else { self.missing.remove(&id) };
        let shown = self.selected == Some(id) && !self.is_blind(id);
        if shown {
            self.preview = Some((id, preview));
            self.fitted.preview = None;
        }
        known || shown
    }

    /// The content of the item chosen, once it was read.
    pub(super) fn chosen_preview(&self) -> Option<&BoardPreview> {
        let (id, preview) = self.preview.as_ref()?;
        (self.selected == Some(*id) && !self.is_blind(*id)).then_some(preview)
    }

    /// What it would show now and has not been given. Nothing is asked for
    /// an item that is hidden. `holds` says whether the device has the picture
    /// of a key.
    pub fn wants(&self, holds: impl Fn(u64) -> bool) -> BoardWants {
        if self.phase != BoardPhase::List {
            return BoardWants::default();
        }
        let image = |id: &u64| self.listed.get(*id).is_some_and(|item| item.kind == Kind::Image) && !self.is_blind(*id);
        let in_view = self.layout().lines_in_view(&self.lines, self.scroll);
        let ids = self.lines[in_view].iter().filter_map(item_of);
        let read = match &self.preview {
            Some((id, preview)) if self.selected == Some(*id) => *preview != BoardPreview::Image || holds(board_preview_key(*id)),
            _ => false,
        };
        BoardWants { thumbs: ids.filter(image).collect(), preview: self.selected.filter(|id| !read && !self.is_blind(*id)) }
    }

    /// The moment moves on: what the list says at its foot runs down. Returns
    /// whether the panel changed.
    pub fn tick(&mut self, clock: BoardClock) -> bool {
        let older = clock.minute() != self.clock.minute() && self.phase == BoardPhase::List;
        self.clock = clock;
        let spent = matches!(&self.said, Some((_, ticks)) if *ticks <= 1);
        self.said = self.said.take().filter(|_| !spent).map(|(line, ticks)| (line, ticks - 1));
        let late = self.phase == BoardPhase::Waiting && self.waited < WAIT_TICKS && {
            self.waited += 1;
            self.is_late()
        };
        let let_go = self.acts.pin_full == 1;
        self.acts.pin_full = self.acts.pin_full.saturating_sub(1);
        if let_go {
            self.lines_changed();
        }
        older || spent || late || let_go
    }

    /// Whether the list has been on its way for long enough to say so.
    pub(super) fn is_late(&self) -> bool {
        self.phase == BoardPhase::Waiting && self.waited >= WAIT_TICKS
    }

    /// What showed is hidden: its content is let go, here and by the
    /// application.
    pub(super) fn cover(&mut self) {
        (self.revealed, self.preview, self.fitted.preview, self.covered) = (None, None, None, true);
    }

    /// Whether something was hidden since the last ask, so that its pictures
    /// are to go.
    pub fn take_covered(&mut self) -> bool {
        std::mem::take(&mut self.covered)
    }
}
