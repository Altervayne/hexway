//! Where the parts of the items' card sit: the way back out of a second ring,
//! the ring itself, a line per slot, and the foot with the count and "Add an
//! item". A card too narrow for a line's name beside its buttons puts them
//! under it, on every line alike.

// -- Crate Imports --
use super::model::RingPageModel;
use crate::locale::Catalog;
use crate::render::{LogicalRect, TextStyle};
use crate::ui::controls::{BUTTON_HEIGHT, SMALL_BUTTON_HEIGHT, wrap};
use crate::ui::settings::content::RowText;
use crate::ui::settings::copy;
use crate::ui::settings::layout::{LayoutInput, RowLayout, rect};
use crate::ui::settings::page_words::{row_help, row_label};
use crate::ui::settings::rows::RowSpec;

/// The room between the card's sides and what is in it.
pub(super) const PADDING: f32 = 16.0;
/// The card of a ring with nothing in it, at its least.
const EMPTY_LEAST: f32 = 180.0;
const HEAD: f32 = 48.0;
pub(super) const PREVIEW: f32 = 318.0;
const LINE: f32 = 40.0;
/// How far under a line's name its buttons go when they do not fit beside it.
const BUTTONS_UNDER: f32 = 32.0;
const FOOT: f32 = 48.0;
pub(super) const TEXT_LINE: f32 = 16.0;
/// Where a line's name starts: past its number and its icon.
pub(super) const NAME_LEFT: f32 = PADDING + 14.0 + 12.0 + 18.0 + 12.0;
/// The narrowest a name may be beside its buttons.
const NAME_LEAST: f32 = 120.0;
/// A line's cross, and the gap between its buttons.
pub(super) const CROSS_WIDTH: f32 = 26.0;
pub(super) const GAP: f32 = 6.0;

/// The card's parts from its top, for one width.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct CardPlan {
    pub(super) head: f32,
    pub(super) line: f32,
    pub(super) lines: usize,
    /// The foot's help, wrapped beside "Add an item".
    pub(super) help: Vec<String>,
    foot: f32,
}

/// The width of the button `key` names, small or not.
pub(super) fn button_room(measure: &dyn Fn(&str, TextStyle) -> f32, words: &str, small: bool) -> f32 {
    let padding = if small { 8.0 } else { 12.0 };
    (measure(words, TextStyle::Caption) + padding * 2.0).ceil()
}

impl CardPlan {
    pub(super) fn of(ring: &RingPageModel, width: f32, measure: &dyn Fn(&str, TextStyle) -> f32, catalog: &Catalog) -> CardPlan {
        let small = |key| button_room(measure, catalog.text(key), true);
        let buttons = small(copy::RING_EDIT_SECOND) + small(copy::RING_UP) + small(copy::RING_DOWN) + CROSS_WIDTH + GAP * 3.0;
        let beside = width - NAME_LEFT - 12.0 - buttons - PADDING >= NAME_LEAST;
        let (held, most) = ring.count();
        let count = catalog.fill(copy::RING_COUNT, [&held.to_string(), &most.to_string()]);
        let add = button_room(measure, catalog.text(copy::RING_ADD), false);
        let room = width - PADDING * 2.0 - measure(&count, TextStyle::Body).ceil() - 12.0 - 12.0 - add;
        let help = wrap(&|text| measure(text, TextStyle::Caption), catalog.text(copy::RING_LEAVES_EMPTY), room.max(80.0));
        CardPlan {
            head: if ring.inside().is_some() { HEAD } else { 0.0 },
            line: if beside { LINE } else { LINE + BUTTONS_UNDER },
            lines: ring.shown().len(),
            foot: (help.len() as f32 * TEXT_LINE + 20.0).max(FOOT),
            help,
        }
    }

    /// Whether a line's buttons go under its name.
    pub(super) fn wraps(&self) -> bool {
        self.line > LINE
    }

    /// The top of line `at`, or of the foot after the last.
    pub(super) fn line_top(&self, at: usize) -> f32 {
        self.head + PREVIEW + at as f32 * self.line
    }

    pub(super) fn height(&self) -> f32 {
        self.line_top(self.lines) + self.foot
    }

    /// The middle of line `at`'s name, and of its buttons, from the card's
    /// top.
    pub(super) fn line_middles(&self, at: usize) -> (f32, f32) {
        let top = self.line_top(at);
        let name = top + LINE / 2.0;
        (name, if self.wraps() { top + LINE - 4.0 + SMALL_BUTTON_HEIGHT / 2.0 } else { name })
    }
}

/// The first-use card's wrapped line and its height.
pub(super) fn first_use(width: f32, measure: &dyn Fn(&str, TextStyle) -> f32, help: &str) -> (Vec<String>, f32) {
    let lines = wrap(&|text| measure(text, TextStyle::Caption), help, (width - PADDING * 2.0).max(80.0));
    let height = (20.0 + 4.0 + lines.len() as f32 * TEXT_LINE + 16.0 + BUTTON_HEIGHT + 48.0).max(EMPTY_LEAST);
    (lines, height)
}

/// The items' card as the row it is: its whole width and height are its
/// control's, and its label shows only in search.
pub(in crate::ui) fn lay_out_card(input: &LayoutInput<'_>, spec: RowSpec, top: f32) -> RowLayout {
    let (left, width) = (input.column_left, input.column_width);
    let ring = &input.model.ring;
    let help = row_help(&spec, input.catalog).unwrap_or_default();
    let height = match ring.is_first_use() {
        true => first_use(width, input.measure, &help).1,
        false => CardPlan::of(ring, width, input.measure, input.catalog).height(),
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
