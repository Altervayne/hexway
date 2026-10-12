//! The centre zone: where the media controls go once the fixed modules are
//! placed. On a docked horizontal bar they sit centred while the window
//! list's run before them holds every button, and slide toward the End zone
//! just far enough when it needs more room, stopping a group gap before it;
//! on islands they are an island of their own before the End islands; on a
//! vertical bar they pack against the End zone. The window list then fills
//! the run up to them. The progress line runs along the screen edge of a
//! horizontal bar, under the whole chip, or inside the island.

// -- Crate Imports --
use super::axis_rect::AxisRect;
use super::layout::{ContainerKind, IslandShape, LayoutModule, WidgetPath, Zone};
use super::media_fit::media_main;
use super::metrics::{GROUP_GAP, GROUP_PLATE_REACH, ISLAND_GAP, ISLAND_RADIUS};
use super::plan::{Item, Plan, PlanContext};
use super::spec::Orientation;
use super::window_list::{WindowListInput, whole_list_run};

/// The progress line's thickness, and how far in it stays on an island.
const LINE: f32 = 2.0;
const ISLAND_LINE_INSET: f32 = 4.0;

impl Plan {
    /// Place the media controls, the centre zone's module at `index`, and
    /// end the window list's run before them. `list` is the window list's
    /// input when the bar has one.
    pub(super) fn place_media(
        &mut self,
        context: &PlanContext<'_>,
        index: usize,
        module: LayoutModule,
        list: Option<&WindowListInput>,
    ) {
        let Some(fit) = context.media else {
            return;
        };
        let spec = context.spec;
        let frame = context.frame;
        let main = media_main(spec, fit);
        let item = Item {
            path: WidgetPath {
                zone: Zone::Center,
                index,
                item: 0,
            },
            module,
        };
        let cross = context.element_cross();
        if spec.is_islands() {
            let padding = frame.island_padding;
            let island = AxisRect {
                main: self.end_start - ISLAND_GAP - main - padding * 2.0,
                main_length: main + padding * 2.0,
                cross: context.offset() + frame.container_inset,
                cross_length: frame.container_cross,
            };
            let shape = match (spec.is_console(), spec.orientation()) {
                (false, _) => IslandShape::Round,
                (true, Orientation::Horizontal) => IslandShape::Hexagon,
                (true, Orientation::Vertical) => IslandShape::VerticalHexagon,
            };
            self.containers.push((ContainerKind::Island { shape, textured: false }, island));
            let rect = AxisRect {
                main: island.main + padding,
                main_length: main,
                cross,
                cross_length: frame.element_cross,
            };
            self.elements.push((item, rect, self.containers.len() - 1, false));
            if spec.orientation() == Orientation::Horizontal {
                let inset = ISLAND_RADIUS.max(padding);
                self.progress_line = Some(AxisRect {
                    main: island.main + inset,
                    main_length: island.main_length - inset * 2.0,
                    cross: island.cross + ISLAND_LINE_INSET,
                    cross_length: LINE,
                });
            }
            self.end_start = island.main;
            return;
        }
        let latest = self.end_start - GROUP_GAP - main;
        let start = if spec.orientation() == Orientation::Horizontal {
            let floor = if context.floor > 0.0 { context.floor + GROUP_GAP } else { 0.0 };
            let earliest = self.start_end + GROUP_GAP + floor;
            let whole = list.map_or(0.0, |list| whole_list_run(context, list));
            let wanted = if whole > 0.0 { self.start_end + GROUP_GAP + whole + GROUP_GAP } else { 0.0 };
            let centre = (context.length - main) / 2.0;
            centre.max(wanted).max(earliest).min(latest)
        } else {
            latest
        };
        let rect = AxisRect {
            main: start,
            main_length: main,
            cross,
            cross_length: frame.element_cross,
        };
        let mut container = 0;
        if spec.is_console() {
            self.containers.push((
                ContainerKind::GroupPlate,
                AxisRect {
                    main: start - GROUP_PLATE_REACH,
                    main_length: main + GROUP_PLATE_REACH * 2.0,
                    cross,
                    cross_length: frame.element_cross,
                },
            ));
            container = self.containers.len() - 1;
        }
        self.elements.push((item, rect, container, false));
        if spec.orientation() == Orientation::Horizontal {
            self.progress_line = Some(AxisRect {
                main: start,
                main_length: main,
                cross: 0.0,
                cross_length: LINE,
            });
        }
        self.end_start = start;
    }
}
