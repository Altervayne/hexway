//! The centred group on a top or bottom bar: Start (its search field where
//! the ladder leaves room, else the logo alone), the hives and the windows,
//! fitted exactly as a left-aligned list over the free
//! run between the side zones, then moved as one so its centre sits on the
//! bar's centre, clamped into the run. Centring moves the group and never
//! refits it. The group lands on a 4 DIP grid, whole device pixels at every
//! 25 percent step, and both ends of the run are pulled onto the grid too, so
//! a clamped group stays crisp.

// -- Crate Imports --
use super::axis_rect::AxisRect;
use super::media_fit::media_main;
use super::metrics::{GROUP_GAP, GROUP_PLATE_REACH, ISLAND_GAP, footprint, start_island_main};
use super::plan::{Item, Plan, PlanContext};
use super::spec::ModuleKind;
use super::window_list::{Fit, LaidList, WindowListInput, lay_window_list, list_padding};

/// The grid a centred group's edges land on.
pub(super) const GRID: f32 = 4.0;
/// How far off a grid line a value may sit and still count as on it.
const GRID_SLACK: f32 = 1e-4;

/// Where a centred group landed along the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct GroupPlace {
    pub(super) start: f32,
    pub(super) length: f32,
    /// The run it lives in, between the side zones.
    pub(super) run: CentredRun,
    /// A side zone kept it off the bar's centre.
    pub(super) clamped: bool,
}

/// The run a centred group lives in, both ends on the grid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct CentredRun {
    pub(super) start: f32,
    pub(super) end: f32,
}

/// The group's head: Start's length along the bar, where the first button
/// stands from the group's start, and what follows the last one.
struct GroupHead {
    start: f32,
    before: f32,
    after: f32,
}

fn group_head(context: &PlanContext<'_>, has_start: bool) -> GroupHead {
    let spec = context.spec;
    let padding = list_padding(context);
    match (spec.is_islands(), has_start) {
        (true, true) => {
            let island = start_island_main(spec, context.compact);
            GroupHead {
                start: island,
                before: island + ISLAND_GAP + padding,
                after: padding,
            }
        }
        (true, false) => GroupHead {
            start: 0.0,
            before: padding,
            after: padding,
        },
        (false, true) => {
            let logo = footprint(ModuleKind::StartButton, spec, context.compact).unwrap_or(0.0);
            GroupHead {
                start: logo,
                before: logo + GROUP_GAP,
                after: 0.0,
            }
        }
        (false, false) => GroupHead {
            start: 0.0,
            before: 0.0,
            after: 0.0,
        },
    }
}

/// Where a centred group lands in its run: the list fitted to the room the
/// head leaves, the group's length, where it starts, and where it would
/// start on the bar's centre.
struct Landing {
    laid: Option<LaidList>,
    length: f32,
    start: f32,
    centred: f32,
}

fn landing(context: &PlanContext<'_>, has_start: bool, list: Option<(usize, &WindowListInput)>, run: CentredRun) -> Landing {
    let head = group_head(context, has_start);
    let room = Plan::centred_list_room(context, run, has_start);
    let laid = list.and_then(|(index, input)| lay_window_list(context, index, input, room));
    let length = match &laid {
        Some(laid) => head.before + laid.extent() + head.after,
        None => head.start,
    };
    let centred = ((context.length - length) / 2.0 / GRID).round() * GRID;
    let mut start = centred.max(run.start);
    if start + length > run.end {
        start = run.start.max(run.end - length);
    }
    Landing { laid, length, start, centred }
}

/// Whether the centred group would be kept off the bar's centre in `run`.
pub(super) fn centred_group_clamps(
    context: &PlanContext<'_>,
    has_start: bool,
    list: Option<(usize, &WindowListInput)>,
    run: CentredRun,
) -> bool {
    let Landing { length, start, centred, .. } = landing(context, has_start, list, run);
    length > 0.0 && start != centred
}

fn ceil_to_grid(value: f32) -> f32 {
    (value / GRID - GRID_SLACK).ceil() * GRID
}

fn floor_to_grid(value: f32) -> f32 {
    (value / GRID + GRID_SLACK).floor() * GRID
}

impl Plan {
    /// The run a centred group lives in: from `start`, past the media at the
    /// bar's start or the bar's own margin, to a group gap (an island gap on
    /// islands) before the End zone.
    pub(super) fn centred_run(&self, context: &PlanContext<'_>, start: f32) -> CentredRun {
        let gap = if context.spec.is_islands() { ISLAND_GAP } else { GROUP_GAP };
        CentredRun {
            start: ceil_to_grid(start),
            end: floor_to_grid(self.end_start - gap),
        }
    }

    /// The run the list's buttons get inside `run`, past the group's head.
    pub(super) fn centred_list_room(context: &PlanContext<'_>, run: CentredRun, has_start: bool) -> f32 {
        let head = group_head(context, has_start);
        run.end - run.start - head.before - head.after
    }

    /// Fit the list over `run`, measure the group, centre it on the bar and
    /// place Start and the list there. `start_items` is the Start button, when
    /// the bar has one; `list` the window list's index and input.
    pub(super) fn place_centred_group(
        &mut self,
        context: &PlanContext<'_>,
        start_items: &[Item],
        list: Option<(usize, &WindowListInput)>,
        run: CentredRun,
    ) -> Option<Fit> {
        let has_start = !start_items.is_empty();
        let head = group_head(context, has_start);
        let Landing { laid, length, start, centred } = landing(context, has_start, list, run);
        let fitted = laid.as_ref().map(|laid| laid.fit);
        if length <= 0.0 {
            return fitted;
        }
        if context.spec.is_islands() {
            self.place_start_islands(context, start_items, start);
        } else if let Some(item) = start_items.first() {
            let rect = AxisRect {
                main: start,
                main_length: head.start,
                cross: context.element_cross(),
                cross_length: context.frame.element_cross,
            };
            let column = (rect.cross, rect.cross_length);
            self.push_docked_group(context.spec, &[(*item, rect)], column, GROUP_PLATE_REACH, context.compact);
        }
        if let Some(laid) = laid {
            self.contain_laid_list(context, laid, start + head.before);
        }
        self.group = Some(GroupPlace {
            start,
            length,
            run,
            clamped: start != centred,
        });
        fitted
    }

    /// Whether a centred bar's End zone leaves room for Start at this step's
    /// form, the list's floor and the media controls, each with its gap.
    pub(super) fn fits_centred(&self, context: &PlanContext<'_>, has_start: bool) -> bool {
        let spec = context.spec;
        let head = group_head(context, has_start);
        let (gap, list_margin, media_padding) = if spec.is_islands() {
            (ISLAND_GAP, ISLAND_GAP + list_padding(context) * 2.0, context.frame.island_padding * 2.0)
        } else {
            (GROUP_GAP, GROUP_GAP, 0.0)
        };
        let list = if context.floor > 0.0 { list_margin + context.floor } else { 0.0 };
        let media = context.media.map_or(0.0, |fit| media_main(spec, fit) + media_padding + gap);
        context.frame.end_margin + head.start + list + gap + media <= self.end_start
    }
}
