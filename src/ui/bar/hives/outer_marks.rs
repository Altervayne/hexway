//! A hive's tab and count drawn outside its plate: where the band leaves at
//! least 3 DIP past the plate's far edge (docked 48 and 40, islands 48, a
//! slim bar), the tab sits just outside that edge, touching it, and the count
//! reaches 3 DIP past the plate's end into the gap. They are drawn in a pass
//! after every element, outside the element's clip, so no neighbour covers
//! them; on a tighter bar both stay inside the plate.

// -- Crate Imports --
use super::hive_parts::{MarkColours, tab_rect};
use crate::config::DockEdge;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::bar::Bar;
use crate::ui::bar::layout::BarLayout;
use crate::ui::bar::spec::{BarLook, BarSpec, Density, ModuleKind, Orientation};

/// How far the count reaches past the plate's end.
const COUNT_REACH: f32 = 3.0;

/// Whether `spec`'s hives draw their tab and count outside the plate.
pub(in crate::ui::bar) fn marks_outside(spec: &BarSpec) -> bool {
    match spec.orientation() {
        // A hive on the dock is its tile alone.
        _ if spec.is_dock() => false,
        Orientation::Vertical => spec.is_slim(),
        Orientation::Horizontal if spec.is_islands() => spec.density() == Density::Comfortable,
        Orientation::Horizontal => spec.density() != Density::Thin,
    }
}

/// The tab just outside `plate`'s far edge, touching it.
pub(in crate::ui::bar) fn outer_tab_rect(plate: LogicalRect, edge: DockEdge) -> LogicalRect {
    let inside = tab_rect(plate, edge);
    let thickness = inside.width().min(inside.height());
    match edge {
        DockEdge::Bottom => LogicalRect {
            top: plate.top - thickness,
            bottom: plate.top,
            ..inside
        },
        DockEdge::Top => LogicalRect {
            top: plate.bottom,
            bottom: plate.bottom + thickness,
            ..inside
        },
        DockEdge::Left => LogicalRect {
            left: plate.right,
            right: plate.right + thickness,
            ..inside
        },
        DockEdge::Right => LogicalRect {
            left: plate.left - thickness,
            right: plate.left,
            ..inside
        },
    }
}

/// The plate the count is placed against: `plate` reaching past its end.
pub(in crate::ui::bar) fn count_plate(plate: LogicalRect, edge: DockEdge) -> LogicalRect {
    match edge {
        DockEdge::Bottom | DockEdge::Top => LogicalRect {
            right: plate.right + COUNT_REACH,
            ..plate
        },
        DockEdge::Left | DockEdge::Right => LogicalRect {
            bottom: plate.bottom + COUNT_REACH,
            ..plate
        },
    }
}

impl Bar {
    /// Each hive's tab and count outside its plate, when the bar has room.
    pub(in crate::ui::bar) fn draw_outer_marks(
        &self,
        context: &mut RenderContext<'_>,
        layout: &BarLayout,
        look: &BarLook<'_>,
    ) -> Result<(), RenderError> {
        if !marks_outside(look.spec) {
            return Ok(());
        }
        let edge = look.spec.edge;
        for element in layout.elements.iter().filter(|element| element.kind == ModuleKind::WindowList) {
            let key = element.path.item;
            let Some(face) = self.window_list.slot(key).and_then(|slot| slot.hive.as_ref()) else {
                continue;
            };
            if self.drag_hides(key) {
                continue;
            }
            let colours = MarkColours::of(face, look.palette);
            context.fill_rect(outer_tab_rect(element.visual, edge), colours.tint)?;
            if let Some((open, all)) = face.count {
                let plate = count_plate(element.visual, edge);
                super::hive_parts::draw_count(context, plate, edge, &format!("{open}/{all}"), look.palette)?;
            }
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{count_plate, marks_outside, outer_tab_rect};
    use crate::config::{BarForm, BarLineup, BarStyle, BarWidth, Details, DockEdge};
    use crate::render::LogicalRect;
    use crate::ui::bar::BarSpec;

    fn spec(edge: DockEdge, form: BarForm, thickness: f32) -> BarSpec {
        BarSpec {
            part: crate::config::BarPart::Whole,
            edge,
            form,
            aesthetic: BarStyle::Premium,
            thickness,
            vertical_width: BarWidth::Slim,
            details: Details::default(),
            clock_seconds: false,
            lineup: BarLineup::default(),
            media_titles: true,
            status_icons: crate::config::StatusIcons::ALL,
            alignment: crate::config::BarAlignment::Left,
            media_place: crate::config::MediaPlace::BarEnd,
            centred_media_place: crate::config::CentredMediaPlace::Left,
            start_search: crate::config::StartButtonSearch::WhenRoom,
            show_desktop: true,
            reserved_middle: false,
            language_pair: false,
        }
    }

    #[test]
    fn the_marks_go_outside_only_where_the_gutter_holds_them() {
        assert!(marks_outside(&spec(DockEdge::Bottom, BarForm::Docked, 48.0)));
        assert!(marks_outside(&spec(DockEdge::Bottom, BarForm::Docked, 40.0)));
        assert!(!marks_outside(&spec(DockEdge::Bottom, BarForm::Docked, 32.0)));
        assert!(marks_outside(&spec(DockEdge::Top, BarForm::Islands, 48.0)));
        assert!(!marks_outside(&spec(DockEdge::Top, BarForm::Islands, 40.0)));
        assert!(marks_outside(&spec(DockEdge::Left, BarForm::Docked, 48.0)));
    }

    #[test]
    fn the_tab_touches_the_far_edge_from_outside_on_every_edge_and_stays_in_the_gutter() {
        let plate = LogicalRect {
            left: 100.0,
            top: 4.0,
            right: 144.0,
            bottom: 44.0,
        };
        for edge in [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right] {
            let tab = outer_tab_rect(plate, edge);
            let touches = match edge {
                DockEdge::Bottom => tab.bottom == plate.top,
                DockEdge::Top => tab.top == plate.bottom,
                DockEdge::Left => tab.left == plate.right,
                DockEdge::Right => tab.right == plate.left,
            };
            assert!(touches, "{edge:?}: {tab:?}");
            assert!(tab.width().min(tab.height()) <= 3.0, "{edge:?}");
        }
        assert_eq!(count_plate(plate, DockEdge::Bottom).right, 147.0);
        assert_eq!(count_plate(plate, DockEdge::Left).bottom, 47.0);
    }
}
