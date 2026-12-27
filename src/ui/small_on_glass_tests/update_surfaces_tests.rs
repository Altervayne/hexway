//! The update's small surfaces: its card in everything it can say, and the
//! line after an update.

// -- Crate Imports --
use super::surfaces_tests::{Surface, surface};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{RenderContext, RenderDevice};
use crate::ui::update::sample_tests::{every_card, offered};
use crate::ui::update::{UPDATE_CARD_SIZE, UpdateCard, UpdateLine, card_face, line_words, update_line_size};

/// The update's card in each of its states, and the line after an update.
pub(super) fn updates(device: &RenderDevice, palette: Palette, style: BarStyle) -> Vec<Surface> {
    let mut all = Vec::new();
    let state = offered();
    for (name, shown) in every_card() {
        let face = card_face(&state, shown, Catalog::english()).expect("a face");
        let mut card = UpdateCard::default();
        let size = (UPDATE_CARD_SIZE.width, UPDATE_CARD_SIZE.height);
        all.push(surface(&format!("update, {name}"), size, move |context| card.draw(context, (&palette, style), &face)));
    }
    let words = line_words(state.running(), Catalog::english());
    let size = update_line_size(&device.text_core().measure_context(), &words, Catalog::english());
    let mut line = UpdateLine::default();
    let draw = move |context: &mut RenderContext<'_>| line.draw(context, (&palette, style), &words, Catalog::english());
    all.push(surface("the line after an update", (size.width, size.height), draw));
    all
}
