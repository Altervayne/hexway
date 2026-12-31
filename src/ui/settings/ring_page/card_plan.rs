//! Where the parts of the items' card sit: the head with the way back out of a
//! second ring and the choice of view, the ring or the lines with the ring
//! beside them (over them in a narrow card), the strip about the chosen item,
//! and the foot with the count and "Add an item". A card too narrow for a
//! line's name beside its buttons puts them under it, on every line alike.

// -- Crate Imports --
use super::RingPart;
use super::model::RingKind;
use super::strip::{StripPlan, plan_strip};
use crate::config::RingEditor;
use crate::locale::Catalog;
use crate::render::{LogicalRect, TextStyle};
use crate::ui::controls::{BUTTON_HEIGHT, SMALL_BUTTON_HEIGHT, wrap};
use crate::ui::settings::content::RowText;
use crate::ui::settings::copy;
use crate::ui::settings::layout::{LayoutInput, RowLayout, rect};
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::page_words::{row_help, row_label};
use crate::ui::settings::rows::RowSpec;

/// The room between the card's sides and what is in it.
pub(super) const PADDING: f32 = 16.0;
/// The card of a ring with nothing in it, at its least, and the room its one
/// free slot takes over the words.
const EMPTY_LEAST: f32 = 180.0;
pub(super) const EMPTY_RING: f32 = 208.0;
pub(super) const HEAD: f32 = 48.0;
/// The ring's height where it is changed, and in a narrow card.
const CANVAS: f32 = 348.0;
const NARROW_CANVAS: f32 = 308.0;
/// A card narrower than this shows its ring's signposts narrowed.
const NARROW_RING: f32 = 530.0;
/// The room beside the lines the ring takes, the narrowest card that has it,
/// and the ring's height over the lines of a narrower one.
pub(super) const BESIDE: f32 = 292.0;
const BESIDE_LEAST: f32 = 560.0;
const OVER: f32 = 308.0;
const LINE: f32 = 40.0;
/// How far under a line's name its buttons go when they do not fit beside it.
const BUTTONS_UNDER: f32 = 32.0;
const FOOT: f32 = 48.0;
pub(super) const TEXT_LINE: f32 = 16.0;
/// Where a line's name starts: past its grip, its number and its icon.
pub(super) const NAME_LEFT: f32 = PADDING + 12.0 + 8.0 + 14.0 + 12.0 + 18.0 + 12.0;
/// The narrowest a name may be beside its buttons.
const NAME_LEAST: f32 = 120.0;
/// A line's cross, and the gap between buttons.
pub(super) const CROSS_WIDTH: f32 = 26.0;
pub(super) const GAP: f32 = 6.0;

/// The card's parts for one width, each from the card's top left.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CardPlan {
    pub(super) list: bool,
    /// Where the ring is drawn.
    pub(super) ring: LogicalRect,
    /// Whether that box is too narrow for signposts of the ring's own width.
    pub(super) narrow_ring: bool,
    /// Where the lines go, in the list.
    pub(super) lines: LogicalRect,
    pub(super) line: f32,
    pub(super) strip: StripPlan,
    pub(super) foot_top: f32,
    foot: f32,
    /// The foot's help, wrapped beside "Add an item".
    pub(super) help: Vec<String>,
}

/// The width of the button `key` names, small or not.
pub(super) fn button_room(measure: &dyn Fn(&str, TextStyle) -> f32, words: &str, small: bool) -> f32 {
    let padding = if small { 8.0 } else { 12.0 };
    (measure(words, TextStyle::Caption) + padding * 2.0).ceil()
}

impl CardPlan {
    pub(super) fn of(model: &SettingsModel, width: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> CardPlan {
        let ring = &model.ring;
        let list = model.settings.ring.editor == RingEditor::List;
        let places = ring.places();
        let beside = list && width >= BESIDE_LEAST;
        let lines_width = if beside { width - BESIDE } else { width };
        let has_second = ring.shown().iter().flatten().any(|line| line.kind == RingKind::Second);
        let edit = if has_second { button_room(measure, catalog.text(copy::RING_EDIT_SECOND), true) + GAP } else { 0.0 };
        let fits = lines_width - NAME_LEFT - 12.0 - edit - CROSS_WIDTH - PADDING >= NAME_LEAST;
        let line = if fits { LINE } else { LINE + BUTTONS_UNDER };
        let lines_height = places as f32 * line;
        let (ring_box, lines) = match (list, beside) {
            (false, _) => {
                let height = if width < NARROW_RING { NARROW_CANVAS } else { CANVAS };
                let ring_box = rect(0.0, HEAD, width, HEAD + height);
                (ring_box, rect(0.0, ring_box.bottom, width, ring_box.bottom))
            }
            (true, true) => {
                let height = lines_height.max(OVER);
                (rect(lines_width, HEAD, width, HEAD + height), rect(0.0, HEAD, lines_width, HEAD + height))
            }
            (true, false) => (rect(0.0, HEAD, width, HEAD + OVER), rect(0.0, HEAD + OVER, width, HEAD + OVER + lines_height)),
        };
        let strip = plan_strip(ring, ring_box.bottom.max(lines.bottom), width, measure, catalog);
        let (held, most) = ring.count();
        let count = catalog.fill(copy::RING_COUNT, [&held.to_string(), &most.to_string()]);
        let add = button_room(measure, catalog.text(copy::RING_ADD), false);
        let room = width - PADDING * 2.0 - measure(&count, TextStyle::Body).ceil() - 12.0 - 12.0 - add;
        let words = if ring.is_full() { copy::RING_FULL } else { copy::RING_STAYS };
        let help = wrap(&|text| measure(text, TextStyle::Caption), catalog.text(words), room.max(80.0));
        CardPlan {
            list,
            narrow_ring: ring_box.width() < NARROW_RING,
            ring: ring_box,
            lines,
            line,
            foot_top: strip.bottom,
            foot: (help.len() as f32 * TEXT_LINE + 20.0).max(FOOT),
            strip,
            help,
        }
    }

    /// Whether a line's buttons go under its name.
    pub(super) fn wraps(&self) -> bool {
        self.line > LINE
    }

    /// The top of line `at`.
    pub(super) fn line_top(&self, at: usize) -> f32 {
        self.lines.top + at as f32 * self.line
    }

    pub(super) fn height(&self) -> f32 {
        self.foot_top + self.foot
    }

    /// The middle of line `at`'s name, and of its buttons, from the card's
    /// top.
    pub(super) fn line_middles(&self, at: usize) -> (f32, f32) {
        let top = self.line_top(at);
        let name = top + LINE / 2.0;
        (name, if self.wraps() { top + LINE - 4.0 + SMALL_BUTTON_HEIGHT / 2.0 } else { name })
    }

    /// The part of the card `part` is in, from the card's top.
    pub(super) fn band_of(&self, part: RingPart) -> (f32, f32) {
        match part {
            RingPart::Back | RingPart::View(_) => (0.0, HEAD),
            RingPart::Slot(at) | RingPart::Shut(at) | RingPart::Remove(at) | RingPart::Edit(at) if self.list => {
                (self.line_top(at), self.line_top(at) + self.line)
            }
            RingPart::Slot(_) | RingPart::Shut(_) | RingPart::Gap(_) | RingPart::BackCell => (self.ring.top, self.ring.bottom),
            RingPart::Open | RingPart::Again | RingPart::Out | RingPart::Into(_) | RingPart::Drop => {
                (self.strip.top, self.strip.bottom)
            }
            _ => (self.foot_top, self.height()),
        }
    }
}

/// The first-use card's wrapped line and its height.
pub(super) fn first_use(width: f32, measure: &dyn Fn(&str, TextStyle) -> f32, help: &str) -> (Vec<String>, f32) {
    let lines = wrap(&|text| measure(text, TextStyle::Caption), help, (width - PADDING * 2.0).max(80.0));
    let height = (20.0 + 4.0 + lines.len() as f32 * TEXT_LINE + 16.0 + BUTTON_HEIGHT + 48.0).max(EMPTY_LEAST);
    (lines, height + EMPTY_RING)
}

/// The items' card as the row it is: its whole width and height are its
/// control's, and its label shows only in search.
pub(in crate::ui) fn lay_out_card(input: &LayoutInput<'_>, spec: RowSpec, top: f32) -> RowLayout {
    let (left, width) = (input.column_left, input.column_width);
    let help = row_help(&spec, input.catalog).unwrap_or_default();
    let height = match input.model.ring.is_first_use() {
        true => first_use(width, input.measure, &help).1,
        false => CardPlan::of(input.model, width, input.measure, input.catalog).height(),
    };
    let bounds = rect(left, top, left + width, top + height);
    RowLayout {
        spec,
        text: RowText { label: row_label(&spec, input.catalog).unwrap_or_default(), ..RowText::default() },
        bounds,
        label_box: LogicalRect { bottom: top, ..bounds },
        help_lines: Vec::new(),
        note_lines: Vec::new(),
        lead_lines: 0,
        control: bounds,
        reset: None,
        separated: false,
    }
}
