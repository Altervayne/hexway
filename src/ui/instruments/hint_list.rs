//! The hint under an instrument bar: the tool's keys as a list of items on a
//! contrast plate, each a chord and the words of what it does, or one
//! sentence when the tool has something to warn of. The plate hugs the list,
//! sits 6 DIP under the bar's plate and is centred on it, always one line.
//! A list wider than the work area less 48 DIP gives up words first: the
//! lowest-priority items use their short labels, then whole items go, lowest
//! priority first. Priority 0 never goes. The link to every shortcut is the
//! last thing to appear, only when the whole list still fits with it.

// -- Std Imports --
use std::cmp::Reverse;

// -- Crate Imports --
use super::bar_state::{BarControl, BarPlaced};
use super::contrast_plate::draw_contrast_plate;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ChipLook, Join, chip_joined, joined_width};
use crate::ui::copy::KeyPart;

/// The plate's height, its padding, and its gap under the bar.
const HEIGHT: f32 = 24.0;
const PADDING: f32 = 8.0;
const GAP: f32 = 6.0;
/// Between an item's chord and its words.
const LABEL_GAP: f32 = 4.0;
/// A divider's room each side, its height, and the room it takes with its
/// own hairline counted as a DIP.
const DIVIDER_ROOM: f32 = 12.0;
const DIVIDER_HEIGHT: f32 = 14.0;
const DIVIDER_SPAN: f32 = DIVIDER_ROOM * 2.0 + 1.0;
/// What the plate leaves of the work area's width: its margin each side.
const SCREEN_MARGIN: f32 = 24.0;
/// The underline's drop below the words' middle.
const UNDERLINE_DROP: f32 = 7.0;

/// The link's place among the bar's parts: past every part a tool has.
pub(in crate::ui) const ALL_KEYS_PART: usize = usize::MAX;
/// The control the link answers as.
pub(super) const ALL_KEYS: BarControl = BarControl { part: ALL_KEYS_PART, option: 0 };

/// One item of a hint list: a chord and what it does, and how long a narrow
/// list keeps it (0 is never dropped).
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct HintItem<'a> {
    pub(in crate::ui) parts: Vec<KeyPart>,
    pub(in crate::ui) label: &'a str,
    /// The words a narrow list uses before it drops the item.
    pub(in crate::ui) short: Option<&'a str>,
    pub(in crate::ui) priority: u8,
    /// What stands between the chips: a plus for a chord, a slash for keys
    /// either of which does it.
    pub(in crate::ui) join: Join,
    /// The item names what is happening now, so its words take the accent.
    pub(in crate::ui) lit: bool,
}

/// What a bar says under itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum BarHint<'a> {
    /// A sentence in the primary ink: what the tool cannot do now.
    Warning(&'a str),
    /// The tool's keys, and the words of the link to every shortcut.
    Keys { items: &'a [HintItem<'a>], link: &'a str },
}

/// Where the hint's items and link sit, in the overlay's DIPs.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct HintLaid {
    shown: Vec<ShownItem>,
    pub(super) link: Option<LogicalRect>,
}

/// An item the plate shows: which one, in which words, and its extent.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ShownItem {
    index: usize,
    short: bool,
    left: f32,
    right: f32,
}

/// An item's width in its two forms, and its priority.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ItemSize {
    pub(super) full: f32,
    pub(super) short: Option<f32>,
    pub(super) priority: u8,
}

impl ItemSize {
    fn width(&self, short: bool) -> f32 {
        match (short, self.short) {
            (true, Some(short)) => short,
            _ => self.full,
        }
    }
}

/// What a list keeps in `room`: the items in their order, which of them in
/// their short words, whether the link shows, and the plate's width.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fit {
    pub(super) shown: Vec<(usize, bool)>,
    pub(super) link: bool,
    pub(super) width: f32,
}

/// Shorten, then drop, from the lowest priority up (the last item first
/// among equals), until the list fits `room`; the link needs `link` more.
/// Once an item has gone, the labels are measured again from their full
/// words and shortened only as far as the rest needs.
pub(super) fn fit(sizes: &[ItemSize], link: f32, room: f32) -> Fit {
    let mut kept: Vec<(usize, bool)> = (0..sizes.len()).map(|index| (index, false)).collect();
    let width = |kept: &[(usize, bool)], with_link: bool| -> f32 {
        let items: f32 = kept.iter().map(|&(index, short)| sizes[index].width(short)).sum();
        let breaks = kept.len().saturating_sub(1) + usize::from(with_link && !kept.is_empty());
        PADDING * 2.0 + items + breaks as f32 * DIVIDER_SPAN + if with_link { link } else { 0.0 }
    };
    let mut weakest: Vec<usize> = (0..sizes.len()).collect();
    weakest.sort_by_key(|&index| (Reverse(sizes[index].priority), Reverse(index)));
    for &index in &weakest {
        if width(&kept, false) <= room {
            break;
        }
        kept[index].1 = sizes[index].short.is_some();
    }
    for &index in &weakest {
        if width(&kept, false) <= room {
            break;
        }
        if sizes[index].priority > 0 {
            kept.retain(|&(kept_index, _)| kept_index != index);
        }
    }
    if kept.len() < sizes.len() {
        // What went made room: words come back where the rest now fits.
        kept.iter_mut().for_each(|(_, short)| *short = false);
        for &index in &weakest {
            if width(&kept, false) <= room {
                break;
            }
            if let Some(place) = kept.iter_mut().find(|(kept_index, _)| *kept_index == index) {
                place.1 = sizes[index].short.is_some();
            }
        }
    }
    let link_fits = width(&kept, true) <= room;
    Fit { width: width(&kept, link_fits), link: link_fits, shown: kept }
}

/// Hang a note of `words` on a plate of its own under the hint, centred on
/// the bar, so the keys stay listed beside what the tool notes.
pub(in crate::ui) fn place_note(measure: &dyn Fn(&str, TextStyle) -> f32, placed: &mut BarPlaced, words: &str) {
    let width = (measure(words, TextStyle::Caption) + PADDING * 2.0).ceil();
    let left = ((placed.plate.left + placed.plate.right - width) / 2.0).round();
    let top = placed.hint.bottom + GAP;
    placed.note = Some(LogicalRect { left, top, right: left + width, bottom: top + HEIGHT });
}

/// Draw the note `place_note` hung, when there is one.
pub(in crate::ui) fn draw_note(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    placed: &BarPlaced,
    words: &str,
) -> Result<(), RenderError> {
    let Some(rect) = placed.note else {
        return Ok(());
    };
    draw_contrast_plate(context, palette, style, rect)?;
    context.draw_text(words, TextStyle::Caption, rect, palette.text_primary, TextAlignment::Center)
}

/// An item's sizes in `measure`'s DIPs.
pub(super) fn item_size(measure: &dyn Fn(&str, TextStyle) -> f32, item: &HintItem<'_>) -> ItemSize {
    let chord = joined_width(&item.parts, item.join, measure);
    let with = |words: &str| chord + LABEL_GAP + measure(words, TextStyle::Caption).ceil();
    ItemSize { full: with(item.label), short: item.short.map(with), priority: item.priority }
}

/// Lay the hint out under the bar's `plate`: its rectangle and what it shows.
pub(super) fn place_hint(
    measure: &dyn Fn(&str, TextStyle) -> f32,
    hint: &BarHint<'_>,
    plate: LogicalRect,
    work_width: f32,
) -> (LogicalRect, HintLaid) {
    let under = |width: f32| {
        let left = ((plate.left + plate.right - width) / 2.0).round();
        let top = plate.bottom + GAP;
        LogicalRect { left, top, right: left + width, bottom: top + HEIGHT }
    };
    match *hint {
        BarHint::Warning(words) => {
            (under((measure(words, TextStyle::Caption) + PADDING * 2.0).ceil()), HintLaid::default())
        }
        BarHint::Keys { items, link } => {
            let sizes: Vec<ItemSize> = items.iter().map(|item| item_size(measure, item)).collect();
            // No words: the link never fits, so none shows.
            let link_width = if link.is_empty() { f32::INFINITY } else { measure(link, TextStyle::Caption).ceil() };
            let fitted = fit(&sizes, link_width, work_width - SCREEN_MARGIN * 2.0);
            let rect = under(fitted.width.ceil());
            let mut left = rect.left + PADDING;
            let mut shown = Vec::with_capacity(fitted.shown.len());
            for &(index, short) in &fitted.shown {
                let right = left + sizes[index].width(short);
                shown.push(ShownItem { index, short, left, right });
                left = right + DIVIDER_SPAN;
            }
            let link_bounds = LogicalRect { left, top: rect.top, right: left + link_width, bottom: rect.bottom };
            let link = fitted.link.then_some(link_bounds);
            (rect, HintLaid { shown, link })
        }
    }
}

/// Draw the hint where `placed` put it; `link_hovered` lights the link.
pub(super) fn draw_hint(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    hint: &BarHint<'_>,
    (placed, link_hovered): (&BarPlaced, bool),
) -> Result<(), RenderError> {
    let rect = placed.hint;
    match *hint {
        BarHint::Warning(words) => {
            draw_contrast_plate(context, palette, style, rect)?;
            context.draw_text(words, TextStyle::Caption, rect, palette.text_primary, TextAlignment::Center)
        }
        BarHint::Keys { items, link } => {
            draw_contrast_plate(context, palette, style, rect)?;
            let middle = (rect.top + rect.bottom) / 2.0;
            let hairline = context.dpi_scale().device_pixel();
            let laid = &placed.laid;
            let divider = |left: f32| LogicalRect {
                left,
                top: middle - DIVIDER_HEIGHT / 2.0,
                right: left + hairline,
                bottom: middle + DIVIDER_HEIGHT / 2.0,
            };
            for (place, shown) in laid.shown.iter().enumerate() {
                let item = &items[shown.index];
                let chips = (&item.parts[..], item.join);
                let ended = chip_joined(context, (palette, style), chips, (shown.left, middle), ChipLook::BAR)?;
                let words = if shown.short { item.short.unwrap_or(item.label) } else { item.label };
                let bounds = LogicalRect { left: ended + LABEL_GAP, top: rect.top, right: shown.right + 1.0, bottom: rect.bottom };
                let ink = if item.lit { palette.written.accent } else { palette.text_secondary };
                context.draw_text(words, TextStyle::Caption, bounds, ink, TextAlignment::Leading)?;
                if place + 1 < laid.shown.len() || laid.link.is_some() {
                    context.fill_rect(divider(shown.right + DIVIDER_ROOM), palette.stroke_subtle)?;
                }
            }
            let Some(bounds) = laid.link else {
                return Ok(());
            };
            let ink = if link_hovered { palette.text_primary } else { palette.text_secondary };
            context.draw_text(link, TextStyle::Caption, bounds, ink, TextAlignment::Leading)?;
            let underline = LogicalRect {
                left: bounds.left,
                top: middle + UNDERLINE_DROP,
                right: bounds.right,
                bottom: middle + UNDERLINE_DROP + hairline,
            };
            context.fill_rect(underline, ink)
        }
    }
}
