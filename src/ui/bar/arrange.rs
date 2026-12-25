//! The layout's pass down the ladder: at each step the fixed modules are
//! placed and tested against what the window list's floor and the media
//! controls need, and the first step that fits is kept. Before any window
//! folds into "+N", the media controls on a top or bottom bar give way too,
//! from their full form to the untitled, then the minimal one. The window
//! list then fits its run, after the Start zone or as a centred group.

// -- Crate Imports --
use super::centred_group::{CentredRun, centred_group_clamps};
use super::dock;
use super::layout::{BarLayout, LayoutModule, TrayFit, WidgetPath, Zone, finish};
use super::media_fit::{FitStep, MediaFit, ladder};
use super::metrics::{CrossFrame, RESERVE_HALF, cross_frame, start_always_compact};
use super::plan::{Item, Plan, PlanContext};
use super::spec::{BarSpec, ModuleKind, Orientation};
use super::window_list::{WindowListInput, list_floor, whole_list_run};
use crate::render::LogicalSize;

/// The media controls' forms, from the fullest.
const MEDIA_FITS: [MediaFit; 3] = [MediaFit::Full, MediaFit::Untitled, MediaFit::Minimal];

/// Lay out a bar of `bar_size` with nothing in its centre zone.
#[cfg(test)]
pub(super) fn lay_out(
    spec: &BarSpec,
    bar_size: LogicalSize,
    start: &[LayoutModule],
    end: &[LayoutModule],
    window_list: &WindowListInput,
) -> BarLayout {
    lay_out_zones(spec, bar_size, [start, &[], end], window_list, TrayFit::default())
}

/// One placement try with the media controls placed: the plan, the run a
/// centred group lives in, and the room the window list's buttons get.
struct Arranged {
    plan: Plan,
    run: CentredRun,
    room: f32,
}

/// What every try of one bar shares.
struct Placing<'bar> {
    spec: &'bar BarSpec,
    frame: CrossFrame,
    size: (f32, f32),
    zones: [&'bar [LayoutModule]; 3],
    media: Option<(usize, LayoutModule)>,
    list: Option<(usize, &'bar WindowListInput)>,
    start_items: Vec<Item>,
    tray: TrayFit,
}

impl Placing<'_> {
    fn context(&self, step: &FitStep, media: Option<MediaFit>) -> PlanContext<'_> {
        let mut context = PlanContext {
            spec: self.spec,
            frame: &self.frame,
            length: self.size.0,
            band: self.size.1,
            compact: step.compact,
            drop_telemetry: step.drop_telemetry,
            drop_world: step.drop_world,
            media: media.filter(|_| !step.drop_media),
            compact_chips: step.compact_chips,
            drop_date: step.drop_date,
            last_step: step.drop_media,
            floor: 0.0,
            tray_fold: step.tray_fold,
            tray_hidden: self.tray.hidden,
        };
        context.floor = if self.list.is_some() { list_floor(&context) } else { 0.0 };
        context
    }

    fn arrange(&self, context: &PlanContext<'_>) -> Arranged {
        let [start, _, end] = self.zones;
        let mut plan = Plan::build(context, start, end);
        let lo = match self.media {
            Some((index, module)) => plan.place_media(context, index, module, self.list.map(|(_, input)| input)),
            None => context.frame.end_margin,
        };
        plan.place_chips(context, end);
        plan.place_app_name(context, start);
        let run = plan.centred_run(context, lo);
        let room = if self.spec.is_centred() {
            Plan::centred_list_room(context, run, !self.start_items.is_empty())
        } else {
            let (run_start, run_end) = plan.list_run(context);
            run_end - run_start
        };
        Arranged { plan, run, room }
    }

    /// Whether Start's search field, at the step `context` was made for,
    /// leaves the window list (`whole` long) too little room, or keeps a
    /// centred group off the bar's centre.
    fn field_crowds(&self, context: &PlanContext<'_>, whole: f32) -> bool {
        let Arranged { run, room, .. } = self.arrange(context);
        let has_start = !self.start_items.is_empty();
        (self.list.is_some() && whole > room)
            || (self.spec.is_centred() && centred_group_clamps(context, has_start, self.list, run))
    }
}

/// Lay out a bar of `bar_size`. `zones` are the start, centre and end
/// zones' modules in order; a module with no footprint is skipped. A bar too
/// short for its content gives way down the ladder (`media_fit`), keeping the
/// window list's floor; the Start button, the status cluster and the clock
/// always stay, and tray icons fold behind the chevron before the world
/// clocks drop. A dock lays out a row of its own.
pub(super) fn lay_out_zones(
    spec: &BarSpec,
    bar_size: LogicalSize,
    zones: [&[LayoutModule]; 3],
    window_list: &WindowListInput,
    tray: TrayFit,
) -> BarLayout {
    let [start, center, _] = zones;
    if spec.is_dock() {
        return dock::lay_out(spec, bar_size, start, window_list);
    }
    let horizontal = spec.orientation() == Orientation::Horizontal;
    let size = if horizontal { (bar_size.width, bar_size.height) } else { (bar_size.height, bar_size.width) };
    let list_index = start.iter().position(|module| module.kind == ModuleKind::WindowList);
    let listed = !window_list.keys.is_empty() && window_list.mode.is_some();
    let bar = Placing {
        spec,
        frame: cross_frame(spec),
        size,
        zones,
        media: center
            .iter()
            .position(|module| module.kind == ModuleKind::Media)
            .map(|index| (index, center[index])),
        list: list_index.filter(|_| listed).map(|index| (index, window_list)),
        start_items: start
            .iter()
            .enumerate()
            .filter(|(_, module)| module.kind == ModuleKind::StartButton)
            .map(|(index, module)| Item {
                path: WidgetPath { zone: Zone::Start, index, item: 0 },
                module: *module,
            })
            .collect(),
        tray,
    };
    let steps: Vec<_> = ladder(spec, start_always_compact(spec), tray.icons).collect();
    for (number, step) in steps.iter().enumerate() {
        let probe = bar.context(step, bar.media.map(|_| step.media));
        // A top bar is judged with the media controls and the chips placed.
        let fits = if spec.is_top_bar() {
            bar.arrange(&probe).plan.clears(&probe)
        } else {
            Plan::build(&probe, start, zones[2]).fits(&probe, !bar.start_items.is_empty())
        };
        if !fits && number + 1 < steps.len() {
            continue;
        }
        // The media controls give way, form by form, before any window folds
        // into "+N"; a side bar keeps the ladder's form.
        let forms: Vec<Option<MediaFit>> = match bar.media {
            Some(_) if horizontal => MEDIA_FITS.iter().filter(|fit| **fit >= step.media).map(|fit| Some(*fit)).collect(),
            Some(_) => vec![Some(step.media)],
            None => vec![None],
        };
        let whole = bar.list.map_or(0.0, |(_, input)| whole_list_run(&probe, input));
        // The search field gives way first: before a window folds into "+N"
        // or the media lose their title, and on a centred bar before the
        // group would leave the bar's centre.
        if !step.compact && number + 1 < steps.len() && bar.field_crowds(&probe, whole) {
            continue;
        }
        let mut chosen = None;
        for form in forms {
            let context = bar.context(step, form);
            let arranged = bar.arrange(&context);
            let room = arranged.room;
            chosen = Some((form, arranged));
            if bar.list.is_none() || whole <= room {
                break;
            }
        }
        let Some((form, Arranged { mut plan, run, .. })) = chosen else {
            break;
        };
        let context = bar.context(step, form);
        // The window list fits the run the fixed modules leave and never
        // takes part in their ladder.
        let fitted = if spec.is_centred() {
            plan.place_centred_group(&context, &bar.start_items, bar.list, run)
        } else {
            list_index.and_then(|index| plan.place_window_list(&context, index, window_list))
        };
        let progress_line = plan.progress_line;
        let sliver = if spec.show_desktop { bar.frame.end_margin } else { 0.0 };
        // A top bar with no Start at its corner leaves that stretch dead, as
        // a centred bar does, and no hit area reaches into a reserved middle.
        let dead_start = spec.is_centred() || (spec.is_top_bar() && bar.start_items.is_empty());
        let floor = if spec.reserved_middle { size.0 / 2.0 + RESERVE_HALF } else { 0.0 };
        let mut layout = finish(plan, spec.edge, size, sliver, (dead_start, floor));
        layout.list_labelled = spec.is_wide() || fitted.is_some_and(|fitted| fitted.labelled);
        layout.media_fit = form.unwrap_or(step.media);
        layout.tray_fold = step.tray_fold;
        layout.progress_line = progress_line.map(|line| line.to_rect(spec.edge, size.1));
        return layout;
    }
    BarLayout::default()
}

impl super::Bar {
    /// Whether this bar, centred, could not centre even the logo with no
    /// windows and no media: its end reaches the middle. The logo alone is
    /// judged, as the search field gives way to it first. A side bar never
    /// centres, and a bar not drawn yet is not known to be short.
    pub fn cannot_centre(&self) -> bool {
        let spec = BarSpec {
            alignment: crate::config::BarAlignment::Centred,
            start_search: crate::config::StartButtonSearch::Off,
            ..self.spec
        };
        if !spec.is_centred() || self.bar_size.width <= 0.0 {
            return false;
        }
        let [start, end] = [Zone::Start, Zone::End].map(|zone| self.modules_for(zone));
        let tray = {
            let shown = self.status.tray.borrow();
            TrayFit { icons: shown.on_bar.len(), hidden: !shown.hidden.is_empty() }
        };
        let layout = lay_out_zones(&spec, self.bar_size, [&start, &[], &end], &WindowListInput::default(), tray);
        layout.group.is_some_and(|group| group.clamped)
    }
}
