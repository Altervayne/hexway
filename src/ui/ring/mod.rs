//! The quick ring as drawn: a comb cell per slot round a hexagon hub, and under
//! them the aimed item's full name. Where the cells sit and what is aimed come
//! from `crate::ring`; here are the faces (`words`), the boxes inside each cell
//! (`layout`), the plates (`plate`), the tip (`tip`) and the drawing of the
//! whole (`draw`).

// -- Crate Imports --
use crate::render::{DpiScale, Glyph, LogicalPoint, LogicalSize};
use crate::ring::{Aim, Layout};
use crate::ui::start::{IconOf, IconRequest, icon_key};

// Submodules.
mod draw;
#[cfg(test)]
mod draw_tests;
mod layout;
mod plate;
mod tip;
mod words;

pub(crate) use draw::draw_ring as draw_quick_ring;
pub(crate) use words::{choose_items as choose_ring_items, ring_face, second_ring_face};

/// The side of an item's icon, in DIPs at every ring size, as its text is.
const ICON_SIDE: f32 = 20.0;

#[derive(Clone, Debug)]
pub(crate) enum RingIcon {
    Glyph(&'static Glyph),
    /// An app's or a file's own icon; the name's initial stands in until the
    /// device holds it.
    Picture(IconOf),
}

/// What a filled slot shows.
#[derive(Clone, Debug)]
pub(crate) struct RingFace {
    pub(crate) name: String,
    pub(crate) icon: RingIcon,
    /// Why the item cannot be picked; its cell is dimmed.
    pub(crate) why: Option<String>,
    /// It opens a second ring.
    pub(crate) opens: bool,
}

/// What one ring shows.
pub(crate) struct RingView<'a> {
    /// One per slot, in slot order; none is an empty slot.
    pub(crate) faces: &'a [Option<RingFace>],
    pub(crate) layout: &'a Layout,
    pub(crate) aim: Option<Aim>,
    /// The words in the hub while it is not aimed.
    pub(crate) centre_words: Option<&'a str>,
    /// The picked slot while it runs: the others fade.
    pub(crate) only: Option<usize>,
}

/// Where the ring is drawn, in the window's DIPs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RingStage {
    pub(crate) centre: LogicalPoint,
    /// The ring's size, 1.0 for medium.
    pub(crate) size: f32,
    /// The window's size: the screen the tip stays on.
    pub(crate) screen: LogicalSize,
}

/// The icons `faces` want at `scale`.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing asks for the pictures yet"))]
pub(crate) fn icon_requests(faces: &[Option<RingFace>], scale: DpiScale) -> Vec<IconRequest> {
    let pixels = scale.logical_to_physical(ICON_SIDE).max(1) as u32;
    faces
        .iter()
        .flatten()
        .filter_map(|face| match &face.icon {
            RingIcon::Picture(of) => Some(IconRequest { key: icon_key(of, pixels), of: of.clone(), pixels }),
            RingIcon::Glyph(_) => None,
        })
        .collect()
}
