//! The centre zone: where the media controls go once the fixed modules are
//! placed. On a docked horizontal bar they sit in the middle while the window
//! list's run before them holds every button and slide toward the End zone
//! just far enough when it needs more room; at the bar's end they pack against
//! the End zone, a premium hairline between; on a centred bar they may sit at
//! the bar's start instead, the side the centred group leaves free, the
//! hairline after them. On islands they are an island of their own, before the
//! End islands or at the bar's start; on a vertical bar they pack against the
//! End zone. The progress line runs along the screen edge of a horizontal bar,
//! under the whole chip, or inside the island.

// -- Crate Imports --
use super::axis_rect::AxisRect;
use super::layout::{ContainerKind, IslandShape, LayoutModule, WidgetPath, Zone};
use super::media_fit::media_main;
use super::metrics::{GROUP_GAP, GROUP_PLATE_REACH, ISLAND_GAP, ISLAND_RADIUS};
use super::plan::{Item, Plan, PlanContext};
use super::spec::{MediaSpot, Orientation};
use super::window_list::{WindowListInput, whole_list_run};

/// The progress line's thickness, and how far in it stays on an island.
const LINE: f32 = 2.0;
const ISLAND_LINE_INSET: f32 = 4.0;

impl Plan {
    /// Place the media controls, the centre zone's module at `index`, and
    /// end the window list's run before them or start a centred group's run
    /// after them. `list` is the window list's input when the bar has one.
    /// Returns where the run a centred group lives in starts.
    pub(super) fn place_media(
        &mut self,
        context: &PlanContext<'_>,
        index: usize,
        module: LayoutModule,
        list: Option<&WindowListInput>,
    ) -> f32 {
        let start_of_run = context.frame.end_margin;
        let Some(fit) = context.media else {
            return start_of_run;
        };
        let spec = context.spec;
        let main = media_main(spec, fit);
        let item = Item {
            path: WidgetPath {
                zone: Zone::Center,
                index,
                item: 0,
            },
            module,
        };
        let spot = spec.media_spot();
        if spec.is_islands() {
            let padding = context.frame.island_padding;
            let at = match spot {
                MediaSpot::Left => context.frame.end_margin,
                _ => self.end_start - ISLAND_GAP - main - padding * 2.0,
            };
            let island = self.media_island(context, item, at, main);
            if spot == MediaSpot::Left {
                return island.main_end() + ISLAND_GAP;
            }
            self.end_start = island.main;
            return start_of_run;
        }
        let horizontal = spec.orientation() == Orientation::Horizontal;
        let latest = self.end_start - GROUP_GAP - main;
        let start = match spot {
            MediaSpot::Left => context.frame.end_margin,
            MediaSpot::Middle if horizontal => {
                let floor = if context.floor > 0.0 { context.floor + GROUP_GAP } else { 0.0 };
                let earliest = self.start_end + GROUP_GAP + floor;
                let whole = list.map_or(0.0, |list| whole_list_run(context, list));
                let wanted = if whole > 0.0 { self.start_end + GROUP_GAP + whole + GROUP_GAP } else { 0.0 };
                let centre = (context.length - main) / 2.0;
                centre.max(wanted).max(earliest).min(latest)
            }
            _ => latest,
        };
        self.docked_media(context, item, start, main);
        let premium = horizontal && !spec.is_console();
        match spot {
            MediaSpot::Left => {
                if premium {
                    self.push_separator(spec, context.frame, start + main + GROUP_GAP / 2.0, context.element_cross());
                }
                start + main + GROUP_GAP
            }
            _ => {
                if premium && spot == MediaSpot::BarEnd {
                    self.push_separator(spec, context.frame, self.end_start - GROUP_GAP / 2.0, context.element_cross());
                }
                self.end_start = start;
                start_of_run
            }
        }
    }

    /// The media controls' own island from `at`, with the progress line inside
    /// it on a horizontal bar.
    fn media_island(&mut self, context: &PlanContext<'_>, item: Item, at: f32, main: f32) -> AxisRect {
        let spec = context.spec;
        let frame = context.frame;
        let padding = frame.island_padding;
        let island = AxisRect {
            main: at,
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
            cross: context.element_cross(),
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
        island
    }

    /// The media controls on a docked bar from `start`: on the strip, or on a
    /// plate of their own in console, the progress line on the screen edge
    /// under the whole chip of a horizontal bar.
    fn docked_media(&mut self, context: &PlanContext<'_>, item: Item, start: f32, main: f32) {
        let cross = context.element_cross();
        let frame = context.frame;
        let rect = AxisRect {
            main: start,
            main_length: main,
            cross,
            cross_length: frame.element_cross,
        };
        let mut container = 0;
        if context.spec.is_console() {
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
        if context.spec.orientation() == Orientation::Horizontal {
            self.progress_line = Some(AxisRect {
                main: start,
                main_length: main,
                cross: 0.0,
                cross_length: LINE,
            });
        }
    }
}
