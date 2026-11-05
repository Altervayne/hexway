//! The key hints at the window's foot: each key of the window's table that
//! has a hint as its chips (a plus between them, the arrows one chip) and the
//! word for what it does, in the table's order, Esc first. When the row is
//! too narrow for them all the last ones go, one at a time, until it fits;
//! Esc, which closes the window, never goes, so the row always names the way
//! out and nothing runs past the column.

// -- Crate Imports --
use super::keys::{ConverterKey, KEYS, KeyCommand, keycap_parts};
use super::page::{HINT_GAP, hints_rect};
use super::window::Scene;
use crate::locale::Catalog;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ChipLook, chip_chord, chord_width};
use crate::ui::copy::KeyPart;

/// Between a hint's chips and its word.
const CAP_GAP: f32 = 5.0;

/// One hint measured: its key, its chips and its word, and the widths of the
/// chips and the word.
struct Hint<'a> {
    entry: &'a ConverterKey,
    cap: Vec<KeyPart>,
    word: &'a str,
    cap_width: f32,
    word_width: f32,
}

impl Hint<'_> {
    fn width(&self) -> f32 {
        self.cap_width + CAP_GAP + self.word_width
    }
}

/// The hints that fit a row `room` wide, in the table's order.
fn laid<'a>(context: &RenderContext<'_>, catalog: &'a Catalog, room: f32) -> Vec<Hint<'a>> {
    let mut hints: Vec<Hint<'a>> = KEYS
        .iter()
        .filter_map(|entry| {
            let word = catalog.text(entry.hint?);
            let cap = keycap_parts(entry, catalog);
            let cap_width = chord_width(&cap, &|text, style| context.measure_text(text, style).width);
            let word_width = context.measure_text(word, TextStyle::Label).width.ceil();
            Some(Hint { entry, cap, word, cap_width, word_width })
        })
        .collect();
    let widths: Vec<f32> = hints.iter().map(Hint::width).collect();
    let never_dropped: Vec<bool> = hints.iter().map(|hint| hint.entry.command == KeyCommand::Close).collect();
    let mut stays = kept(&widths, &never_dropped, room).into_iter();
    hints.retain(|_| stays.next().unwrap_or(false));
    hints
}

/// Which hints of these `widths` stay in a row `room` wide: the last goes
/// first, one at a time, until the rest fit with `HINT_GAP` between them;
/// one marked never dropped stays whatever the room.
fn kept(widths: &[f32], never_dropped: &[bool], room: f32) -> Vec<bool> {
    let mut kept = vec![true; widths.len()];
    let needed = |kept: &[bool]| {
        let shown: Vec<f32> = widths.iter().zip(kept).filter(|(_, stays)| **stays).map(|(width, _)| *width).collect();
        shown.iter().sum::<f32>() + HINT_GAP * shown.len().saturating_sub(1) as f32
    };
    while needed(&kept) > room {
        let Some(last) = (0..kept.len()).rev().find(|&at| kept[at] && !never_dropped[at]) else {
            break;
        };
        kept[last] = false;
    }
    kept
}

pub(super) fn draw_hints(context: &mut RenderContext<'_>, scene: &Scene<'_>) -> Result<(), RenderError> {
    let row = hints_rect(scene.size.height);
    let middle = (row.top + row.bottom) / 2.0;
    let mut left = row.left;
    for hint in laid(context, scene.catalog, row.width()) {
        let chips_end = chip_chord(context, (scene.palette, scene.style), &hint.cap, (left, middle), ChipLook::LIST)?;
        let text = LogicalRect { left: chips_end + CAP_GAP, right: chips_end + CAP_GAP + hint.word_width, ..row };
        context.draw_text(hint.word, TextStyle::Label, text, scene.palette.text_tertiary, TextAlignment::Leading)?;
        left = text.right + HINT_GAP;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HINT_GAP, hints_rect, kept, laid};
    use crate::locale::Catalog;
    use crate::render::RenderDevice;

    #[test]
    fn the_last_hints_go_first_and_the_one_that_closes_stays_whatever_the_room() {
        let widths = [70.0, 80.0, 115.0, 140.0];
        let never = [true, false, false, false];
        assert_eq!(kept(&widths, &never, 1000.0), [true; 4], "all of them when they fit");
        assert_eq!(kept(&widths, &never, 368.0), [true, true, true, false], "category goes before swap, copy and close");
        assert_eq!(kept(&widths, &never, 200.0), [true, true, false, false]);
        assert_eq!(kept(&widths, &never, 10.0), [true, false, false, false], "close stays in no room at all");
        let exact = 80.0 + 115.0 + 70.0 + HINT_GAP * 2.0;
        assert_eq!(kept(&widths, &never, exact), [true, true, true, false], "a row that fits exactly keeps them");
    }

    #[test]
    fn at_every_scale_in_both_languages_the_row_fits_the_column_and_names_copy_and_the_way_out() {
        let device = RenderDevice::new().expect("a render device");
        let room = hints_rect(400.0).width();
        for percent in [100_u32, 125, 150, 200, 250] {
            device
                .draw_pixels(560 * percent / 100, 96 * percent / 100, |context| {
                    for tag in ["en", "fr"] {
                        let catalog = Catalog::bundled(tag).expect("bundled");
                        let hints = laid(context, catalog, room);
                        let ids: Vec<&str> = hints.iter().map(|hint| hint.entry.id).collect();
                        assert_eq!(ids.first(), Some(&"converter.close"), "{tag} at {percent}: {ids:?}");
                        assert_eq!(ids.get(1), Some(&"converter.copy"), "{tag} at {percent}: {ids:?}");
                        // Category is the first to go; chips make it the widest.
                        assert!(!ids.contains(&"converter.category"), "{tag} at {percent}: {ids:?}");
                        let across: f32 = hints.iter().map(|hint| hint.width()).sum::<f32>() + HINT_GAP * (hints.len() - 1) as f32;
                        assert!(across <= room, "{tag} at {percent}: {across} of {room}");
                    }
                    Ok(())
                })
                .expect("drawn");
        }
    }
}
