//! Where Start opens from the Start button: against an island's own outline,
//! standing off it toward the work area, or flush on a docked band with its
//! seam under the logo. On a centred bar Start opens centred on the bar
//! instead, so its tiles stay in one place as windows come and go, and slides
//! along just far enough to keep the logo a seam's length inside its edge. From a
//! dock it stands off the plate, centred on the plate's row by the same rule.
//! From a top bar's corner it stands off the band at the bar's start.

// -- Crate Imports --
use super::Bar;
use super::layout::{ContainerKind, WidgetPath};
use super::pointer::StartAnchor;
use super::spec::{ModuleKind, Orientation};
use crate::config::DockEdge;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::START_SIZE;
use crate::ui::widgets::logo_center;

/// How far Start stands off an island it opens from.
const START_ISLAND_GAP: f32 = 8.0;
/// How far inside Start's edge the logo's centre always stays: the seam's
/// length.
const SEAM_INSIDE: f32 = 24.0;

/// Where Start (`width` long) begins along a centred bar `length` long, for
/// the logo at `logo`: on the bar's centre, slid toward the logo just far
/// enough to keep it inside. The work area's clamp comes after.
pub(super) fn centred_start_left(length: f32, width: f32, logo: f32) -> f32 {
    ((length - width) / 2.0).min(logo - SEAM_INSIDE).max(logo + SEAM_INSIDE - width)
}

impl Bar {
    /// Where Start opens from this bar's Start button, from the last frame.
    pub fn start_button_anchor(&self) -> Option<StartAnchor> {
        self.start_button_anchor_for(START_SIZE.width)
    }

    /// Where a Start `start_width` of this bar's DIPs long opens from this
    /// bar's Start button: Start drawn at a smaller scale than the bar's is
    /// shorter on it, which moves where a centred bar centres it.
    pub fn start_button_anchor_for(&self, start_width: f32) -> Option<StartAnchor> {
        let path = self
            .layout
            .elements
            .iter()
            .find(|element| element.kind == ModuleKind::StartButton)?
            .path;
        self.start_anchor_for(path, start_width)
    }

    /// Where what stands in Start's place opens, a panel or a chip `width` of
    /// this bar's DIPs long: as Start does, except on a dock, where it begins
    /// at the plate's own start. Only Start is centred there.
    pub fn panel_anchor_for(&self, width: f32) -> Option<StartAnchor> {
        let mut anchor = self.start_button_anchor_for(width)?;
        let plate = self.layout.dock_plate().filter(|_| self.spec.is_dock());
        if let Some((plate, _)) = plate {
            let button = self.start_menu_button()?;
            (anchor.rect.left, anchor.rect.right) = (self.row_ends(plate).0, button.right);
        }
        Some(anchor)
    }

    /// The Start button as drawn, from the last frame.
    fn start_menu_button(&self) -> Option<LogicalRect> {
        let button = self.layout.elements.iter().find(|element| element.kind == ModuleKind::StartButton)?;
        Some(button.visual)
    }

    /// Whether `position` is on the Start button, from the last frame.
    pub fn start_button_at(&self, position: LogicalPoint) -> bool {
        let path = self.hit_test(position);
        self.layout.elements.iter().any(|element| element.kind == ModuleKind::StartButton && Some(element.path) == path)
    }

    /// What a menu opened from the Start button stands off, in the bar's
    /// DIPs, from the last frame: an island's own outline, or the button
    /// across the whole band of a docked bar.
    pub fn start_menu_anchor(&self) -> Option<LogicalRect> {
        let element = self.layout.elements.iter().find(|element| element.kind == ModuleKind::StartButton)?;
        let container = self.layout.containers.get(element.container)?;
        if container.kind.floats() {
            let (left, right) = self.row_ends(container.bounds);
            return Some(LogicalRect { left, right, ..container.bounds });
        }
        let visual = element.visual;
        Some(match self.spec.orientation() {
            Orientation::Horizontal => LogicalRect { top: 0.0, bottom: self.bar_size.height, ..visual },
            Orientation::Vertical => LogicalRect { left: 0.0, right: self.bar_size.width, ..visual },
        })
    }

    /// Where the ground `bounds` begins and ends as what opens from Start stands
    /// on it: the row's own ends on a dock, whose spread plate has none.
    fn row_ends(&self, bounds: LogicalRect) -> (f32, f32) {
        let row = self.layout.group.filter(|_| self.spec.is_dock());
        row.map_or((bounds.left, bounds.right), |row| (row.start, row.start + row.length))
    }

    /// How far under the top of its window the bar's ground begins, in the
    /// bar's DIPs, from the last frame: a dock's plate; zero on any other bar,
    /// which stands on its whole band.
    pub fn ground_inset(&self) -> f32 {
        self.layout.dock_plate().map_or(0.0, |(plate, _)| plate.top)
    }

    /// Where Start opens from the element at `path`.
    pub(super) fn start_anchor(&self, path: WidgetPath) -> Option<StartAnchor> {
        self.start_anchor_for(path, START_SIZE.width)
    }

    /// Where Start, `start_width` long, opens from the element at `path`: an
    /// island's own outline, standing off it toward the work area; on a docked
    /// bar the element's span across the whole band, so Start sits flush on
    /// the band's edge. Along a centred bar the anchor's start is where Start
    /// begins.
    fn start_anchor_for(&self, path: WidgetPath, start_width: f32) -> Option<StartAnchor> {
        let element = self
            .layout
            .elements
            .iter()
            .find(|element| element.path == path)?;
        let container = self.layout.containers.get(element.container)?;
        // Start is centred on the dock's row, read at rest so a grown icon
        // moves nothing; any other surface stands over its own button.
        if let ContainerKind::DockPlate(_) = container.kind {
            let (plate, visual) = (container.bounds, element.visual);
            let mut rect = LogicalRect { left: visual.left, top: plate.top - START_ISLAND_GAP, right: visual.right, bottom: plate.bottom };
            if element.kind == ModuleKind::StartButton {
                let (start, end) = self.row_ends(plate);
                let logo = (visual.left + visual.right) / 2.0;
                rect.left = start + centred_start_left(end - start, start_width, logo - start);
                rect.right = rect.left + (visual.right - start);
            }
            return Some(StartAnchor { rect, seam_center: None });
        }
        // In a top bar's corner Start stands off the band at the bar's own start,
        // as it stands off the plate on a dock.
        if self.spec.is_top_bar() && element.kind == ModuleKind::StartButton {
            let bottom = self.bar_size.height + START_ISLAND_GAP;
            let rect = LogicalRect { left: 0.0, top: 0.0, right: element.visual.right, bottom };
            return Some(StartAnchor { rect, seam_center: None });
        }
        let centred = |mut rect: LogicalRect| {
            if self.spec.is_centred() && element.kind == ModuleKind::StartButton {
                let logo = logo_center(element.visual, element.compact, self.spec.is_islands()).x;
                let left = centred_start_left(self.bar_size.width, start_width, logo);
                rect.right = left + rect.right - rect.left;
                rect.left = left;
            }
            rect
        };
        if let ContainerKind::Island { .. } = container.kind {
            let mut rect = container.bounds;
            match self.spec.edge {
                DockEdge::Bottom => rect.top -= START_ISLAND_GAP,
                DockEdge::Top => rect.bottom += START_ISLAND_GAP,
                DockEdge::Left => rect.right += START_ISLAND_GAP,
                DockEdge::Right => rect.left -= START_ISLAND_GAP,
            }
            return Some(StartAnchor {
                rect: centred(rect),
                seam_center: None,
            });
        }
        let visual = element.visual;
        let rect = match self.spec.orientation() {
            Orientation::Horizontal => LogicalRect {
                top: 0.0,
                bottom: self.bar_size.height,
                ..visual
            },
            Orientation::Vertical => LogicalRect {
                left: 0.0,
                right: self.bar_size.width,
                ..visual
            },
        };
        Some(StartAnchor {
            rect: centred(rect),
            seam_center: Some(logo_center(visual, element.compact, false)),
        })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::centred_start_left;

    #[test]
    fn start_opens_centred_and_slides_only_to_keep_the_logo_inside() {
        assert_eq!(centred_start_left(1920.0, 600.0, 960.0), 660.0, "the logo under the centre");
        assert_eq!(centred_start_left(1920.0, 600.0, 684.0), 660.0, "still 24 inside its edge");
        assert_eq!(centred_start_left(1920.0, 600.0, 400.0), 376.0, "a long group: slid to keep the seam");
        assert_eq!(centred_start_left(1920.0, 600.0, 1500.0), 924.0, "and toward the end too");
    }
}
