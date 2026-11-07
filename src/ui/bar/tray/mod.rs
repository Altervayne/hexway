//! The tray on a bar: the chevron while any icon is hidden or folded, then
//! the icons on the bar in the person's order, each a cell of its own that
//! answers the pointer. Other apps' pictures arrive decoded at the exact
//! device size and draw one pixel to one pixel; one that never read shows a
//! hollow hexagon. The icons coming, going or changing order wait while the
//! pointer is over the tray or the window list, or anywhere in a Wide bar's
//! grid rows, so nothing moves under a click; a new picture or tooltip lands
//! at once, and so does the person's own drop. When the bar runs short,
//! icons fold behind the chevron (the fit ladder's step), farthest from the
//! clock first, and lead the hidden icons in the overflow.

// Submodules.
mod cells;
mod draw;

pub(in crate::ui) use draw::{TrayCell, TrayChevron, draw_drop_marker, draw_tray_picture, draw_unreadable};
pub use draw::draw_lifted_tray_icon;

// -- Crate Imports --
use super::Bar;
use super::end_groups::is_cell_kind;
use super::spec::ModuleKind;
use super::tray_grid::is_grid;
use crate::render::{DpiScale, LogicalRect};
use crate::ui::copy::ShownText;

/// One tray icon as a bar shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayCellShown {
    /// The icon's id while it lives.
    pub id: u64,
    /// The name it goes by: its tooltip's first line, or the fixed name of
    /// one of Windows' own icons.
    pub name: String,
    /// Its picture's serial, or none when it has no picture that reads.
    pub picture: Option<u64>,
    /// The serial of the picture it showed before, drawn while `picture` is
    /// still on its way to the device.
    pub previous: Option<u64>,
    /// The app's tooltip, as written.
    pub tip: Vec<ShownText>,
    /// A balloon from it nobody has seen yet.
    pub unread: bool,
    /// Its app runs as administrator and refused Hexway's click.
    pub refused: bool,
    /// Its app hid it a moment ago: its slot stays, empty, so a blink never
    /// closes and reopens a gap.
    pub blank: bool,
}

/// What a tray cell shows of its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum CellLook {
    /// Its app hid it a moment ago: the slot stays, empty.
    Blank,
    /// Its picture's serial, then the one it showed before.
    Picture(u64, Option<u64>),
    /// The hollow hexagon of a picture that never read.
    Unreadable,
}

impl TrayCellShown {
    /// What the cell shows: every surface that draws tray cells asks this.
    pub(in crate::ui) fn look(&self) -> CellLook {
        match self.picture {
            _ if self.blank => CellLook::Blank,
            Some(serial) => CellLook::Picture(serial, self.previous.filter(|previous| *previous != serial)),
            None => CellLook::Unreadable,
        }
    }
}

/// The tray as a bar shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayShown {
    /// The icons on the bar, in order, the farthest from the clock first.
    pub on_bar: Vec<TrayCellShown>,
    /// The hidden icons, in order.
    pub hidden: Vec<TrayCellShown>,
    /// The text colour a dark glyph is re-inked to, packed as 0xRRGGBB: a
    /// picture's key changes with it.
    pub ink: u32,
    /// Where a dragged icon would land on the bar: before the icon at this
    /// place, or after the last one.
    pub drop_at: Option<usize>,
}

impl TrayShown {
    /// Whether the tray draws anything at all.
    pub fn is_empty(&self) -> bool {
        self.on_bar.is_empty() && self.hidden.is_empty()
    }

    /// Whether the cells on the bar or their order differ from `other`'s.
    fn same_cells(&self, other: &TrayShown) -> bool {
        let ids = |cells: &[TrayCellShown]| cells.iter().map(|cell| cell.id).collect::<Vec<u64>>();
        ids(&self.on_bar) == ids(&other.on_bar) && self.hidden.is_empty() == other.hidden.is_empty()
    }
}

/// What the pointer is over in the tray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayHit {
    Chevron,
    Icon(u64),
}

/// Where the bar last drew the tray, in bar DIPs: each icon on the bar, the
/// chevron, and the tray's first cell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TrayRects {
    pub cells: Vec<(u64, LogicalRect)>,
    pub chevron: Option<LogicalRect>,
    pub first: Option<LogicalRect>,
}

/// The key a tray picture of `serial` decoded at `pixels` and re-inked to
/// `ink` is kept under: FNV-1a over all three, tagged apart from every
/// other image.
pub fn tray_picture_key(serial: u64, pixels: u32, ink: u32) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in b"tray".iter().chain(&serial.to_le_bytes()).chain(&pixels.to_le_bytes()).chain(&ink.to_le_bytes()) {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The icon cell's side in DIPs; its picture is decoded at this many device
/// pixels.
pub const TRAY_ICON: f32 = 16.0;

impl Bar {
    /// The tray this bar shows; a change of which icons sit on it waits while
    /// the pointer is over the tray or the window list. Returns whether what
    /// the bar shows changed.
    pub fn set_tray(&mut self, shown: TrayShown) -> bool {
        let cells_change = !self.status.tray.borrow().same_cells(&shown);
        if cells_change && self.tray_frozen() {
            self.status.pending_tray = Some(shown);
            return false;
        }
        self.status.pending_tray = None;
        self.put_tray(shown)
    }

    /// Land a tray that waited for the pointer to leave.
    pub(super) fn land_pending_tray(&mut self) -> bool {
        match self.status.pending_tray.take() {
            Some(shown) if !self.tray_frozen() => self.put_tray(shown),
            Some(shown) => {
                self.status.pending_tray = Some(shown);
                false
            }
            None => false,
        }
    }

    fn put_tray(&mut self, shown: TrayShown) -> bool {
        if *self.status.tray.borrow() == shown {
            return false;
        }
        let relaid = !self.status.tray.borrow().same_cells(&shown);
        self.status.tray.replace(shown);
        if relaid {
            let spec = self.spec;
            self.rebuild_zones(&spec);
            self.layout = super::layout::BarLayout::default();
        }
        true
    }

    fn tray_frozen(&self) -> bool {
        !self.interaction.drop_lands
            && (self.window_list.frozen()
                || self.interaction.in_tray_grid
                || self.interaction.hovered.is_some_and(|path| self.tray_path(path).is_some()))
    }

    /// Let the tray take the person's own drop at once, though the pointer
    /// rests in its box (`released`), or hold changes from apps again. Only
    /// what apps change waits for the pointer.
    pub fn release_tray_hold(&mut self, released: bool) {
        self.interaction.drop_lands = released;
    }

    /// Whether `position`, in bar DIPs, lies in the tray grid's box: the rows
    /// its cells fill (the chevron, the icons and the indicators), across
    /// the band. The empty remainder of a part-filled row counts, since an
    /// icon arriving there would land under the pointer.
    pub(super) fn over_tray_grid(&self, position: crate::render::LogicalPoint) -> bool {
        if !is_grid(&self.spec) {
            return false;
        }
        let tray = |element: &&super::layout::PlacedElement| is_cell_kind(element.kind);
        let rows = self.layout.elements.iter().filter(tray).map(|element| (element.visual.top, element.visual.bottom));
        let (top, bottom) = rows.fold((f32::MAX, f32::MIN), |(top, bottom), row| (top.min(row.0), bottom.max(row.1)));
        position.y >= top && position.y < bottom
    }

    /// The tray element at `path`, from the last frame.
    fn tray_path(&self, path: super::layout::WidgetPath) -> Option<TrayHit> {
        let element = self.layout.elements.iter().find(|element| element.path == path)?;
        match element.kind {
            ModuleKind::TrayChevron => Some(TrayHit::Chevron),
            ModuleKind::TrayIcon(slot) => self.status.tray.borrow().on_bar.get(usize::from(slot)).map(|cell| TrayHit::Icon(cell.id)),
            _ => None,
        }
    }

    /// The tray element under `position`, in bar DIPs, from the last frame.
    pub fn tray_at(&self, position: crate::render::LogicalPoint) -> Option<TrayHit> {
        let element = self.layout.elements.iter().find(|element| element.hit.is_some_and(|hit| hit.contains(position)))?;
        self.tray_path(element.path)
    }

    /// How many of the bar's icons the last frame folded behind the chevron.
    pub fn tray_folded(&self) -> usize {
        self.layout.tray_fold
    }

    /// Where the last frame drew the tray.
    pub fn tray_rects(&self) -> TrayRects {
        let shown = self.status.tray.borrow();
        let mut rects = TrayRects::default();
        for element in &self.layout.elements {
            match element.kind {
                ModuleKind::TrayChevron => rects.chevron = Some(element.visual),
                ModuleKind::TrayIcon(slot) => {
                    if let Some(cell) = shown.on_bar.get(usize::from(slot)) {
                        rects.cells.push((cell.id, element.visual));
                    }
                }
                _ => continue,
            }
            rects.first.get_or_insert(element.visual);
        }
        rects
    }

    /// The tray pictures the bar draws, as `(serial, pixels, key)`.
    pub fn wanted_tray_pictures(&self, scale: DpiScale) -> Vec<(u64, u32, u64)> {
        let shown = self.status.tray.borrow();
        let pixels = scale.logical_to_physical(TRAY_ICON).max(1) as u32;
        shown
            .on_bar
            .iter()
            .chain(&shown.hidden)
            .filter_map(|cell| cell.picture)
            .map(|serial| (serial, pixels, tray_picture_key(serial, pixels, shown.ink)))
            .collect()
    }

    /// The serials of every tray picture the bar draws, fallbacks included:
    /// none of them may leave the device.
    pub fn tray_serials(&self) -> Vec<u64> {
        let shown = self.status.tray.borrow();
        shown.on_bar.iter().chain(&shown.hidden).flat_map(|cell| cell.picture.into_iter().chain(cell.previous)).collect()
    }

    /// Where the hidden icons' face opens against: the chevron, else the
    /// tray's first cell, from the last frame.
    pub fn tray_anchor(&self) -> Option<super::StartAnchor> {
        let tray = |kind: ModuleKind| matches!(kind, ModuleKind::TrayChevron | ModuleKind::TrayIcon(_));
        let element = self.layout.elements.iter().find(|element| element.kind == ModuleKind::TrayChevron);
        let element = element.or_else(|| self.layout.elements.iter().find(|element| tray(element.kind)))?;
        self.start_anchor(element.path)
    }

    /// The tray as the bar shows it.
    pub fn tray_shown(&self) -> TrayShown {
        self.status.tray.borrow().clone()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CellLook, TrayCellShown, TrayShown, tray_picture_key};

    fn cell(id: u64) -> TrayCellShown {
        TrayCellShown { id, ..TrayCellShown::default() }
    }

    #[test]
    fn a_blank_cell_shows_nothing_of_its_icon_on_any_surface() {
        let blinking = TrayCellShown { picture: Some(6), previous: Some(5), blank: true, ..cell(1) };
        assert_eq!(blinking.look(), CellLook::Blank, "its picture waits for the blink to end");
        assert_eq!(TrayCellShown { picture: None, ..blinking }.look(), CellLook::Blank, "no hexagon either");
    }

    #[test]
    fn a_cell_shows_its_picture_then_the_one_before_or_the_hexagon() {
        let changed = TrayCellShown { picture: Some(6), previous: Some(5), ..cell(1) };
        assert_eq!(changed.look(), CellLook::Picture(6, Some(5)));
        let settled = TrayCellShown { previous: Some(6), ..changed.clone() };
        assert_eq!(settled.look(), CellLook::Picture(6, None), "its own picture is no fallback");
        assert_eq!(TrayCellShown { previous: None, ..changed.clone() }.look(), CellLook::Picture(6, None), "a first picture");
        assert_eq!(TrayCellShown { picture: None, ..changed }.look(), CellLook::Unreadable);
    }

    #[test]
    fn a_picture_key_changes_with_its_serial_its_size_and_its_ink() {
        let key = tray_picture_key(7, 16, 0xE8E6E2);
        assert_ne!(key, tray_picture_key(8, 16, 0xE8E6E2));
        assert_ne!(key, tray_picture_key(7, 20, 0xE8E6E2));
        assert_ne!(key, tray_picture_key(7, 16, 0xFFFFFF));
        assert_eq!(key, tray_picture_key(7, 16, 0xE8E6E2));
    }

    #[test]
    fn the_cells_change_with_their_order_or_the_first_hidden_icon_but_not_a_tip() {
        let shown = TrayShown { on_bar: vec![cell(1), cell(2)], ..TrayShown::default() };
        let tipped = TrayShown { on_bar: vec![TrayCellShown { tip: vec![crate::ui::copy::ShownText::clean("x")], ..cell(1) }, cell(2)], ..shown.clone() };
        assert!(shown.same_cells(&tipped));
        let swapped = TrayShown { on_bar: vec![cell(2), cell(1)], ..shown.clone() };
        assert!(!shown.same_cells(&swapped));
        let hiding = TrayShown { hidden: vec![cell(3)], ..shown.clone() };
        assert!(!shown.same_cells(&hiding), "the chevron comes");
        let more_hidden = TrayShown { hidden: vec![cell(3), cell(4)], ..shown.clone() };
        assert!(hiding.same_cells(&more_hidden), "a second hidden icon moves nothing on the bar");
        assert!(TrayShown::default().is_empty() && !shown.is_empty());
    }
}
