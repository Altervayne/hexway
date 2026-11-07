//! The key hints at the window's foot: each converter entry of the shortcut
//! tables that has a hint as its chips (a plus between them, the arrows one
//! chip) and the word for what it does, in the tables' order, Esc first. When
//! the row is too narrow for them all the ones of the highest priority go, the
//! last first, until it fits; Esc, which closes the window, never goes, so the
//! row always names the way out and nothing runs past the column. A Tools page
//! has nothing to swap, so its row leaves Swap out.

// -- Crate Imports --
use super::keys::{ConverterKey, KeyCommand, converter_keys, key_parts};
use super::page::{HINT_GAP, PageLayout};
use super::window::Scene;
use crate::locale::{Catalog, TextKey};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ChipLook, chip_chord, chord_width};
use crate::ui::copy::KeyPart;

/// Between a hint's chips and its word.
const CAP_GAP: f32 = 5.0;

const HINT_COPY: TextKey = TextKey::new("converter.hint_copy");
const HINT_SWAP: TextKey = TextKey::new("converter.hint_swap");
const HINT_CATEGORY: TextKey = TextKey::new("converter.hint_category");
const HINT_CLOSE: TextKey = TextKey::new("converter.hint_close");

/// The word after an entry's chips.
fn hint_word(command: KeyCommand) -> Option<TextKey> {
    match command {
        KeyCommand::Close => Some(HINT_CLOSE),
        KeyCommand::Copy => Some(HINT_COPY),
        KeyCommand::Swap => Some(HINT_SWAP),
        KeyCommand::Category => Some(HINT_CATEGORY),
        KeyCommand::Search => None,
    }
}

/// One hint measured: its entry, its chips and its word, and the widths of
/// the chips and the word.
struct Hint<'a> {
    entry: ConverterKey,
    cap: Vec<KeyPart>,
    word: &'a str,
    cap_width: f32,
    word_width: f32,
}

impl Hint<'_> {
    fn width(&self) -> f32 {
        self.cap_width + CAP_GAP + self.word_width
    }

    /// How long a narrow row keeps it: lower is longer, 0 is always.
    fn priority(&self) -> u8 {
        self.entry.def.hint.map_or(u8::MAX, |hint| hint.priority)
    }
}

/// The hints that fit a row `room` wide, in the tables' order.
fn laid<'a>(context: &RenderContext<'_>, catalog: &'a Catalog, (room, on_tool): (f32, bool)) -> Vec<Hint<'a>> {
    let mut hints: Vec<Hint<'a>> = converter_keys()
        .filter(|entry| entry.def.hint.is_some() && !(on_tool && entry.command == KeyCommand::Swap))
        .filter_map(|entry| {
            let word = catalog.text(hint_word(entry.command)?);
            let cap = key_parts(&entry, catalog);
            let cap_width = chord_width(&cap, &|text, style| context.measure_text(text, style).width);
            let word_width = context.measure_text(word, TextStyle::Label).width.ceil();
            Some(Hint { entry, cap, word, cap_width, word_width })
        })
        .collect();
    let widths: Vec<f32> = hints.iter().map(Hint::width).collect();
    let priorities: Vec<u8> = hints.iter().map(Hint::priority).collect();
    let mut stays = kept(&widths, &priorities, room).into_iter();
    hints.retain(|_| stays.next().unwrap_or(false));
    hints
}

/// Which hints of these `widths` stay in a row `room` wide: the one of the
/// highest priority number goes first, the last of equals, one at a time,
/// until the rest fit with `HINT_GAP` between them; priority 0 stays
/// whatever the room.
fn kept(widths: &[f32], priorities: &[u8], room: f32) -> Vec<bool> {
    let mut kept = vec![true; widths.len()];
    let needed = |kept: &[bool]| {
        let shown: Vec<f32> = widths.iter().zip(kept).filter(|(_, stays)| **stays).map(|(width, _)| *width).collect();
        shown.iter().sum::<f32>() + HINT_GAP * shown.len().saturating_sub(1) as f32
    };
    while needed(&kept) > room {
        let Some(last) = (0..kept.len()).filter(|&at| kept[at] && priorities[at] > 0).max_by_key(|&at| (priorities[at], at)) else {
            break;
        };
        kept[last] = false;
    }
    kept
}

pub(super) fn draw_hints(context: &mut RenderContext<'_>, scene: &Scene<'_>) -> Result<(), RenderError> {
    let row = PageLayout::of(scene.size).hints();
    let middle = (row.top + row.bottom) / 2.0;
    let mut left = row.left;
    for hint in laid(context, scene.catalog, (row.width(), scene.state.tools.shown().is_some())) {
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
    use super::{HINT_GAP, PageLayout, kept, laid};
    use crate::locale::Catalog;
    use crate::render::LogicalSize;
    use crate::ui::converter::page::{CONVERTER_MINIMUM_SIZE, CONVERTER_SIZE};
    use crate::render::RenderDevice;
    use crate::shortcuts::{SURFACE_KEYS, Scope, Surface};

    #[test]
    fn the_hints_of_the_highest_priority_go_first_and_the_one_that_closes_stays_whatever_the_room() {
        let widths = [70.0, 80.0, 115.0, 140.0];
        let priorities = [0, 1, 2, 3];
        assert_eq!(kept(&widths, &priorities, 1000.0), [true; 4], "all of them when they fit");
        assert_eq!(kept(&widths, &priorities, 368.0), [true, true, true, false], "category goes before swap, copy and close");
        assert_eq!(kept(&widths, &priorities, 200.0), [true, true, false, false]);
        assert_eq!(kept(&widths, &priorities, 10.0), [true, false, false, false], "close stays in no room at all");
        let exact = 80.0 + 115.0 + 70.0 + HINT_GAP * 2.0;
        assert_eq!(kept(&widths, &priorities, exact), [true, true, true, false], "a row that fits exactly keeps them");
        assert_eq!(kept(&[70.0, 80.0, 90.0], &[0, 2, 2], 170.0), [true, true, false], "of equals the last goes");
    }

    #[test]
    fn at_every_scale_in_both_languages_the_row_is_the_table_in_its_order_and_fits_the_column() {
        let device = RenderDevice::new().expect("a render device");
        let room = PageLayout::of(CONVERTER_MINIMUM_SIZE).hints().width();
        let roomy = PageLayout::of(CONVERTER_SIZE).hints().width();
        let table: Vec<&str> = SURFACE_KEYS
            .iter()
            .filter(|def| def.scope == Scope::Surface(Surface::Converter) && def.hint.is_some())
            .map(|def| def.id)
            .collect();
        assert_eq!(table, ["converter.close", "converter.copy", "converter.swap", "converter.category"]);
        for percent in [100_u32, 125, 150, 200, 250] {
            device
                .draw_pixels(560 * percent / 100, 96 * percent / 100, |context| {
                    for tag in ["en", "fr"] {
                        let catalog = Catalog::bundled(tag).expect("bundled");
                        let hints = laid(context, catalog, (room, false));
                        let ids: Vec<&str> = hints.iter().map(|hint| hint.entry.def.id).collect();
                        assert_eq!(ids.first(), Some(&"converter.close"), "{tag} at {percent}: {ids:?}");
                        assert_eq!(ids.get(1), Some(&"converter.copy"), "{tag} at {percent}: {ids:?}");
                        assert!(table.starts_with(&ids), "{tag} at {percent}: only the table's first ones, in its order: {ids:?}");
                        // Category is the first to go; chips make it the widest.
                        assert!(!ids.contains(&"converter.category"), "{tag} at {percent}: {ids:?}");
                        let across: f32 = hints.iter().map(|hint| hint.width()).sum::<f32>() + HINT_GAP * (hints.len() - 1) as f32;
                        assert!(across <= room, "{tag} at {percent}: {across} of {room}");
                        let opening = laid(context, catalog, (roomy, false));
                        let kept_ids: Vec<&str> = opening.iter().map(|hint| hint.entry.def.id).collect();
                        assert!(kept_ids.len() >= ids.len() && kept_ids.starts_with(&ids), "{tag} at {percent}: a wider row keeps at least those: {kept_ids:?}");
                        let across: f32 = opening.iter().map(|hint| hint.width()).sum::<f32>() + HINT_GAP * (opening.len() - 1) as f32;
                        assert!(across <= roomy, "{tag} at {percent}: {across} of {roomy}");
                        let large = laid(context, catalog, (PageLayout::of(LogicalSize { width: 1000.0, height: 700.0 }).hints().width(), false));
                        assert_eq!(large.iter().map(|hint| hint.entry.def.id).collect::<Vec<_>>(), table, "{tag} at {percent}: a large window names every key");
                        let wide = laid(context, catalog, (10_000.0, false));
                        assert_eq!(wide.iter().map(|hint| hint.entry.def.id).collect::<Vec<_>>(), table, "{tag}: all of them with room");
                        let page = laid(context, catalog, (10_000.0, true));
                        assert!(page.iter().all(|hint| hint.entry.def.id != "converter.swap"), "{tag}: a Tools page has nothing to swap");
                    }
                    Ok(())
                })
                .expect("drawn");
        }
    }
}
