//! The quick ring as drawn: a comb cell or a name plate per slot round a
//! hexagon hub, and under them the full name of the item aimed by the pointer
//! or focused by the keys, unless its plate shows it whole.
//! A second ring keeps the first one's hub in sight, with a trail to it. Where
//! the cells sit and what is aimed come from `crate::ring`; here are the faces
//! (`words`), the boxes inside each cell (`layout`), what is a signpost's own
//! (`signposts`), the plates (`plate`), the tip (`tip`), what the keys show (`keys`), the trail (`trail`) and the
//! drawing of the whole (`draw`).

// -- Crate Imports --
use crate::render::{DpiScale, Glyph, LogicalPoint, LogicalSize};
use crate::ring::{Aim, Layout, Point};
use crate::ui::ModuleLogo;
use crate::ui::start::{IconOf, IconRequest, icon_key};

// Submodules.
mod draw;
#[cfg(test)]
mod draw_tests;
mod keys;
#[cfg(test)]
mod keys_tests;
mod layout;
#[cfg(test)]
mod logo_picture_tests;
mod marks;
mod name_fit;
#[cfg(test)]
mod name_fit_tests;
#[cfg(test)]
mod not_added_picture_tests;
mod plate;
mod signposts;
#[cfg(test)]
mod signposts_tests;
mod tip;
mod trail;
mod words;

pub(crate) use draw::{draw_icon as draw_ring_icon, draw_marked_ring, draw_ring as draw_quick_ring};
pub(crate) use marks::{RingMarks, draw_cell_alone};
pub(in crate::ui) use layout::dashes;
pub(crate) use signposts::ring_form;
pub(crate) use words::{action_logo, choose_items as choose_ring_items, ring_back, ring_face, second_ring_face};

/// The side of an item's icon, in DIPs at every ring size, as its text is.
const ICON_SIDE: f32 = 20.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RingIcon {
    Glyph(&'static Glyph),
    /// An app's or a file's own icon; the name's initial stands in until the
    /// device holds it.
    Picture(IconOf),
    /// The logo of the module whose action the item starts.
    Logo(ModuleLogo),
}

/// What a filled slot shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RingFace {
    pub(crate) name: String,
    pub(crate) icon: RingIcon,
    /// Why the item cannot be picked; its cell is dimmed.
    pub(crate) why: Option<String>,
    /// The same in more words, for the line under the ring, where `why` is cut
    /// short for its cell.
    pub(crate) tip_why: Option<String>,
    /// It opens a second ring.
    pub(crate) opens: bool,
}

/// What one ring shows.
pub(crate) struct RingView<'a> {
    /// One per slot, in slot order; none is an empty slot.
    pub(crate) faces: &'a [Option<RingFace>],
    pub(crate) layout: &'a Layout,
    /// What the pointer aims at.
    pub(crate) aim: Option<Aim>,
    /// The slot the keys have the focus on.
    pub(crate) focus: Option<usize>,
    /// Draw the number that picks each item.
    pub(crate) numbers: bool,
    /// Under a second ring, the first one's centre from this one's.
    pub(crate) first: Option<Point>,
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
pub(crate) fn icon_requests(faces: &[Option<RingFace>], scale: DpiScale) -> Vec<IconRequest> {
    let pixels = scale.logical_to_physical(ICON_SIDE).max(1) as u32;
    faces
        .iter()
        .flatten()
        .filter_map(|face| match &face.icon {
            RingIcon::Picture(of) => Some(IconRequest { key: icon_key(of, pixels), of: of.clone(), pixels }),
            RingIcon::Glyph(_) | RingIcon::Logo(_) => None,
        })
        .collect()
}
