//! Placing the window list after the fixed modules are placed: the run from
//! the Start zone's end to the End zone's start, minus a group gap at each
//! end (an island gap and the island's padding on islands), filled with
//! buttons the form's cross size, and an overflow tile when they do not all
//! fit. The list is laid out from 0 and then put on the bar, so a centred
//! group can measure it first. Docked premium buttons sit after a hairline;
//! docked console ones on a plate of their own; island ones in an island of
//! their own, the hives in one more before it. A Wide bar lists rows across
//! its column instead, an app's window rows under it.

// -- Crate Imports --
use super::OVERFLOW_KEY;
use super::fit::{CHILD, Fit, FitInput, FitMode, fit, fit_rows};
use super::room::{HIVE_PARTING, button_gap, hive_parting, icon_main, list_padding};
use crate::ui::bar::axis_rect::AxisRect;
use crate::ui::bar::dock::DockSlot;
use crate::ui::bar::layout::{ContainerKind, IslandShape, LayoutModule, WidgetPath, Zone};
use crate::ui::bar::metrics::{GROUP_GAP, GROUP_PLATE_REACH, ISLAND_GAP};
use crate::ui::bar::plan::{Item, Plan, PlanContext};
use crate::ui::bar::spec::{ModuleKind, Orientation};

/// What the layout needs of the window list.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui::bar) struct WindowListInput {
    /// Each slot's key, in order.
    pub(in crate::ui::bar) keys: Vec<u64>,
    /// The keys of each slot's rows under it on a Wide bar, by slot.
    pub(in crate::ui::bar) children: Vec<Vec<u64>>,
    pub(in crate::ui::bar) mode: Option<FitMode>,
    /// How many of the first keys are hives: a group gap parts them from
    /// the windows.
    pub(in crate::ui::bar) hives: usize,
    /// Each slot as the dock's row needs it, in the list's own order whatever a
    /// drag shows; empty on every other bar.
    pub(in crate::ui::bar) dock: Vec<DockSlot>,
}

/// The list fitted to a run and laid out from the run's start at 0: the
/// fit, each button's place, and where the windows begin when the hives
/// stand apart from them.
pub(in crate::ui::bar) struct LaidList {
    pub(in crate::ui::bar) fit: Fit,
    pub(in crate::ui::bar) placed: Vec<(Item, AxisRect)>,
    first_window: Option<usize>,
}

impl LaidList {
    /// How far along the bar the buttons reach from the run's start.
    pub(in crate::ui::bar) fn extent(&self) -> f32 {
        self.placed.last().map_or(0.0, |(_, rect)| rect.main_end())
    }
}

/// Fit the list's buttons to a run `run` long and lay them out from 0. The
/// list's index in the Start zone names its module; each button's item is
/// its slot's key. `None` when nothing shows, not even the "+N" tile.
pub(in crate::ui::bar) fn lay_window_list(
    context: &PlanContext<'_>,
    index: usize,
    input: &WindowListInput,
    run: f32,
) -> Option<LaidList> {
    let mode = input.mode?;
    if input.keys.is_empty() {
        return None;
    }
    let spec = context.spec;
    let wide = spec.is_wide();
    let plate_cross = context.frame.element_cross;
    let icon_main = icon_main(context);
    let gap = button_gap(context);
    // Hives and windows stand a group apart; hives come first, so the
    // overflow rule never folds one away before a window.
    let parted = input.hives > 0 && input.hives < input.keys.len();
    let parting = if parted { hive_parting(context) } else { 0.0 };
    let mut fitted = fit(FitInput {
        run: run - parting,
        slots: input.keys.len(),
        gap,
        icon_main,
        mode: if wide { FitMode::Icons } else { mode },
    });
    let child_keys = |index: usize| input.children.get(index).cloned().unwrap_or_default();
    if wide {
        let counts: Vec<usize> = (0..input.keys.len())
            .map(|index| child_keys(index).len())
            .collect();
        (fitted.visible, fitted.overflow) = fit_rows(run - parting, &counts, gap);
    }
    if fitted.visible == 0 && !fitted.overflow {
        return None;
    }
    let cross = context.element_cross();
    let mut placed: Vec<(Item, AxisRect)> = Vec::new();
    let mut cursor = 0.0;
    let mut push = |key: u64, main_length: f32, before: f32, placed: &mut Vec<(Item, AxisRect)>| {
        let rect = AxisRect {
            main: cursor + before,
            main_length,
            cross,
            cross_length: plate_cross,
        };
        cursor = rect.main_end() + gap;
        placed.push((
            Item {
                path: WidgetPath {
                    zone: Zone::Start,
                    index,
                    item: key,
                },
                module: LayoutModule {
                    kind: ModuleKind::WindowList,
                    interactive: true,
                },
            },
            rect,
        ));
    };
    for (slot, key) in input.keys.iter().take(fitted.visible).enumerate() {
        let before = if parted && slot == input.hives { parting } else { 0.0 };
        push(*key, fitted.button_main, before, &mut placed);
        if wide {
            for child in child_keys(slot) {
                push(child, CHILD, 0.0, &mut placed);
            }
        }
    }
    if fitted.overflow {
        push(OVERFLOW_KEY, icon_main, 0.0, &mut placed);
    }
    let first_window = placed
        .iter()
        .position(|(item, _)| input.keys.get(input.hives) == Some(&item.path.item))
        .filter(|_| parted);
    Some(LaidList {
        fit: fitted,
        placed,
        first_window,
    })
}

impl Plan {
    /// Place the window list's buttons in the run the fixed modules left.
    pub(in crate::ui::bar) fn place_window_list(
        &mut self,
        context: &PlanContext<'_>,
        index: usize,
        input: &WindowListInput,
    ) -> Option<Fit> {
        let (run_start, run_end) = self.list_run(context);
        let laid = lay_window_list(context, index, input, run_end - run_start)?;
        let fitted = laid.fit;
        self.contain_laid_list(context, laid, run_start);
        Some(fitted)
    }

    /// Where the left-aligned list's run starts and ends: a group gap from
    /// the Start zone and the End zone, an island gap and the padding on
    /// islands.
    pub(in crate::ui::bar) fn list_run(&self, context: &PlanContext<'_>) -> (f32, f32) {
        if context.spec.is_islands() {
            let padding = list_padding(context);
            (self.start_end + ISLAND_GAP + padding, self.end_start - ISLAND_GAP - padding)
        } else {
            (self.start_end + GROUP_GAP, self.end_start - GROUP_GAP)
        }
    }

    /// Put `laid` on the bar from `origin`, in its containers.
    pub(in crate::ui::bar) fn contain_laid_list(&mut self, context: &PlanContext<'_>, laid: LaidList, origin: f32) {
        let padding = list_padding(context);
        let placed: Vec<(Item, AxisRect)> = laid
            .placed
            .into_iter()
            .map(|(item, rect)| (item, AxisRect { main: rect.main + origin, ..rect }))
            .collect();
        if let (true, Some(split)) = (context.spec.is_islands(), laid.first_window) {
            // The hives stand in an island of their own before the windows'.
            self.contain_window_list(context, &placed[..split], padding, None);
            self.contain_window_list(context, &placed[split..], padding, None);
            return;
        }
        let parting_at = laid.first_window.map(|at| placed[at].1.main - HIVE_PARTING / 2.0);
        self.contain_window_list(context, &placed, padding, parting_at);
    }

    /// The list's container: a hairline on docked premium, its own plate on
    /// docked console, its own island on islands. On docked premium a second
    /// hairline stands at `parting_at`, between the hives and the windows.
    fn contain_window_list(
        &mut self,
        context: &PlanContext<'_>,
        placed: &[(Item, AxisRect)],
        padding: f32,
        parting_at: Option<f32>,
    ) {
        let (Some(first), Some(last)) = (placed.first(), placed.last()) else {
            return;
        };
        let spec = context.spec;
        let mut container = 0;
        if spec.is_islands() {
            let shape = match (spec.is_console(), spec.orientation()) {
                (false, _) => IslandShape::Round,
                (true, Orientation::Horizontal) => IslandShape::Hexagon,
                (true, Orientation::Vertical) => IslandShape::VerticalHexagon,
            };
            self.containers.push((
                ContainerKind::Island {
                    shape,
                    textured: false,
                },
                AxisRect {
                    main: first.1.main - padding,
                    main_length: last.1.main_end() - first.1.main + padding * 2.0,
                    cross: context.offset() + context.frame.container_inset,
                    cross_length: context.frame.container_cross,
                },
            ));
            container = self.containers.len() - 1;
        } else if spec.is_console() {
            self.containers.push((
                ContainerKind::GroupPlate,
                AxisRect {
                    main: first.1.main - GROUP_PLATE_REACH,
                    main_length: last.1.main_end() - first.1.main + GROUP_PLATE_REACH * 2.0,
                    cross: first.1.cross,
                    cross_length: first.1.cross_length,
                },
            ));
            container = self.containers.len() - 1;
        } else {
            let element_cross = context.element_cross();
            self.push_separator(
                spec,
                context.frame,
                first.1.main - GROUP_GAP / 2.0,
                element_cross,
            );
            if let Some(main) = parting_at {
                self.push_separator(spec, context.frame, main, element_cross);
            }
        }
        for (item, rect) in placed {
            self.elements.push((*item, *rect, container, false));
        }
    }
}
