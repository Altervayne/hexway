//! The ring's own words.

// -- Crate Imports --
use super::{RingFace, RingIcon};
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::ui::glyphs::glyph_edit::PLUS;

const CANCEL: TextKey = TextKey::new("common.cancel");
const EMPTY: TextKey = TextKey::new("ring.empty");
const CHOOSE_ITEMS: TextKey = TextKey::new("ring.choose_items");
const TIP_WHY: TemplateKey<2> = TemplateKey::new("ring.tip_why", ["name", "why"]);

/// The one item of a ring with nothing in it.
pub(crate) fn choose_items(catalog: &Catalog) -> RingFace {
    RingFace {
        name: catalog.text(CHOOSE_ITEMS).to_owned(),
        icon: RingIcon::Glyph(&PLUS),
        why: None,
        opens: false,
    }
}

pub(super) fn cancel(catalog: &Catalog) -> &str {
    catalog.text(CANCEL)
}

pub(super) fn empty(catalog: &Catalog) -> &str {
    catalog.text(EMPTY)
}

/// The line under the ring for an aimed item: its full name, and why it cannot
/// be picked.
pub(super) fn tip_line(face: &RingFace, catalog: &Catalog) -> String {
    match &face.why {
        Some(why) => catalog.fill(TIP_WHY, [&face.name, why]),
        None => face.name.clone(),
    }
}
