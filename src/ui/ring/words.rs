//! The ring's own words, and the face of an item by what it opens.

// -- Crate Imports --
use super::{RingFace, RingIcon};
use crate::config::{Module, ModuleSet, RingTarget, TileTarget};
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::render::Glyph;
use crate::ui::ModuleLogo;
use crate::ui::glyphs::glyph_edit::{BACK, CLOSE, PLUS};
use crate::ui::glyphs::{action_glyph, glyph_set, glyph_settings};
use crate::ui::start::IconOf;
use crate::ui::widget::{Needs, QuickAction};

const CANCEL: TextKey = TextKey::new("common.cancel");
const EMPTY: TextKey = TextKey::new("ring.empty");
const BACK_WORD: TextKey = TextKey::new("ring.back");
const CHOOSE_ITEMS: TextKey = TextKey::new("ring.choose_items");
const TIP_WHY: TemplateKey<2> = TemplateKey::new("ring.tip_why", ["name", "why"]);

/// The one item of a ring with nothing in it.
pub(crate) fn choose_items(catalog: &Catalog) -> RingFace {
    RingFace {
        name: catalog.text(CHOOSE_ITEMS).to_owned(),
        icon: RingIcon::Glyph(&PLUS),
        why: None,
        tip_why: None,
        opens: false,
    }
}

/// The face of an item called `name` that opens `target`, or something this
/// build does not know; `action` is a Hexway action's own.
pub(crate) fn ring_face(name: String, target: Option<&RingTarget>, action: Option<QuickAction>) -> RingFace {
    let glyph: &'static Glyph = match target {
        Some(RingTarget::Tile(TileTarget::App(app))) => {
            return RingFace { name, icon: RingIcon::Picture(IconOf::App(app.clone())), why: None, tip_why: None, opens: false };
        }
        Some(RingTarget::Tile(TileTarget::Path(path))) => {
            return RingFace { name, icon: RingIcon::Picture(IconOf::Path(path.clone())), why: None, tip_why: None, opens: false };
        }
        Some(RingTarget::Tile(TileTarget::Url(_))) => &glyph_set::GLOBE,
        Some(RingTarget::Tile(TileTarget::Command(_))) => &glyph_set::BOLT,
        Some(RingTarget::Tile(TileTarget::Routine(_))) => &glyph_set::SEQUENCE,
        Some(RingTarget::Tile(TileTarget::Builtin(_))) => action.map_or(&glyph_set::BOLT, action_glyph),
        Some(RingTarget::Tile(TileTarget::Launcher(_))) => &glyph_set::PROMPT,
        Some(RingTarget::Hive(_)) => &glyph_settings::HONEYCOMB,
        None => &CLOSE,
    };
    RingFace { name, icon: RingIcon::Glyph(glyph), why: None, tip_why: None, opens: false }
}

/// The logo an item that starts `action` wears: its module's. Snip and the
/// clipboard history open Windows' own without their module, and wear its
/// logo only once it is added.
pub(crate) fn action_logo(action: QuickAction, not_added: ModuleSet) -> Option<ModuleLogo> {
    let added = |module| (!not_added.has(module)).then_some(module);
    let module = match (action, action.needs()) {
        (_, Needs::One(module)) => Some(module),
        (QuickAction::Snip, _) => added(Module::Hexsnap),
        (QuickAction::ClipboardHistory, _) => added(Module::Hexboard),
        _ => None,
    };
    module.map(ModuleLogo::of)
}

/// The face of the item called `name` that opens a second ring.
pub(crate) fn second_ring_face(name: String) -> RingFace {
    RingFace { name, icon: RingIcon::Glyph(&glyph_set::APPS), why: None, tip_why: None, opens: true }
}

/// The face of a second ring's own item, which goes back to the first ring.
pub(crate) fn ring_back(catalog: &Catalog) -> RingFace {
    RingFace {
        name: catalog.text(BACK_WORD).to_owned(),
        icon: RingIcon::Glyph(&BACK),
        why: None,
        tip_why: None,
        opens: false,
    }
}

pub(super) fn cancel(catalog: &Catalog) -> &str {
    catalog.text(CANCEL)
}

pub(crate) fn empty(catalog: &Catalog) -> &str {
    catalog.text(EMPTY)
}

/// The line under the ring for an aimed or focused item: its full name, and
/// why it cannot be picked.
pub(super) fn tip_line(face: &RingFace, catalog: &Catalog) -> String {
    match face.tip_why.as_ref().or(face.why.as_ref()) {
        Some(why) => catalog.fill(TIP_WHY, [&face.name, why]),
        None => face.name.clone(),
    }
}
