//! What a screen's top bar, beside its dock, lays out its own way. Everything
//! stands toward its end, the run and watch chips before the rest. On the main
//! screen the middle of the bar stays empty, and nothing crosses it: a side
//! short of room gives way down a ladder of its own, telemetry and the world
//! clocks first, then the chips their words, then the tray folds, the media
//! controls lose their title and the clock its date. Pure.

// -- Crate Imports --
use super::axis_rect::AxisRect;
use super::layout::{ContainerKind, LayoutModule, WidgetPath, Zone};
use super::media_fit::{FitStep, MediaFit};
use super::metrics::{GROUP_GAP, GROUP_PLATE_REACH, RESERVE_HALF, indicator_gap};
use super::plan::{Item, Plan, PlanContext};
use super::spec::{BarSpec, ModuleKind};
use super::Bar;
use crate::render::LogicalRect;
use crate::ui::widgets::{BarChipKind, BarChips};

/// The ladder of a top bar with `tray_icons` on it, from everything at full
/// size. The date, then the media controls themselves, leave only when nothing
/// else is left to give.
pub(super) fn ladder(tray_icons: usize) -> Vec<FitStep> {
    let mut step = FitStep {
        compact: true,
        media: MediaFit::Full,
        drop_telemetry: false,
        drop_world: false,
        tray_fold: 0,
        compact_chips: false,
        drop_date: false,
        drop_media: false,
    };
    let mut steps = vec![step];
    step.drop_telemetry = true;
    steps.push(step);
    step.drop_world = true;
    steps.push(step);
    step.compact_chips = true;
    steps.push(step);
    for tray_fold in 1..=tray_icons {
        step.tray_fold = tray_fold;
        steps.push(step);
    }
    for media in [MediaFit::Untitled, MediaFit::Minimal] {
        step.media = media;
        steps.push(step);
    }
    step.drop_date = true;
    steps.push(step);
    step.drop_media = true;
    steps.push(step);
    steps
}

/// A top bar ends with its clocks, the world clocks first, whatever follows
/// them in the lineup: the date and the time hold the corner.
pub(super) fn clock_last(kinds: &mut [ModuleKind]) {
    kinds.sort_by_key(|kind| matches!(kind, ModuleKind::WorldClocks(_) | ModuleKind::Clock));
}

impl BarSpec {
    /// Whether the bar is the strip along the top of a screen in dock form.
    pub fn is_top_bar(&self) -> bool {
        self.part == crate::config::BarPart::TopBar
    }
}

impl Plan {
    /// Place the chips of the End zone's `end` modules before everything
    /// already placed there.
    pub(super) fn place_chips(&mut self, context: &PlanContext<'_>, end: &[LayoutModule]) {
        let chips: Vec<(Item, f32)> = end
            .iter()
            .enumerate()
            .filter_map(|(index, module)| {
                let ModuleKind::Chip(_, size) = module.kind else {
                    return None;
                };
                let item = Item { path: WidgetPath { zone: Zone::End, index, item: 0 }, module: *module };
                let main = match (context.compact_chips, size.short) {
                    (false, _) => f32::from(size.full),
                    (true, 0) => context.frame.element_cross,
                    (true, short) => f32::from(short),
                };
                Some((item, main))
            })
            .collect();
        if chips.is_empty() {
            return;
        }
        let spec = context.spec;
        let gap = indicator_gap(spec);
        let total: f32 = chips.iter().map(|(_, main)| main).sum::<f32>() + gap * (chips.len() - 1) as f32;
        let start = self.end_start - GROUP_GAP - total;
        let cross = context.element_cross();
        let mut cursor = start;
        let placed: Vec<(Item, AxisRect)> = chips
            .into_iter()
            .map(|(item, main)| {
                let rect = AxisRect { main: cursor, main_length: main, cross, cross_length: context.frame.element_cross };
                cursor = rect.main_end() + gap;
                (item, rect)
            })
            .collect();
        if !spec.is_console() {
            self.push_separator(spec, context.frame, self.end_start - GROUP_GAP / 2.0, cross);
        }
        let column = (cross, context.frame.element_cross);
        self.push_docked_group(spec, &placed, column, GROUP_PLATE_REACH, context.compact_chips);
        self.end_start = start;
    }

    /// Whether everything toward a top bar's end keeps out of the middle the
    /// bar reserves, or with none, of the Start zone.
    pub(super) fn clears(&self, context: &PlanContext<'_>) -> bool {
        let bound = if context.spec.reserved_middle {
            context.length / 2.0 + RESERVE_HALF
        } else if self.start_end > 0.0 {
            self.start_end + GROUP_GAP
        } else {
            context.frame.end_margin
        };
        self.elements
            .iter()
            .filter(|(item, ..)| item.path.zone != Zone::Start)
            .all(|(_, rect, container, _)| match self.containers.get(*container) {
                Some((ContainerKind::GroupPlate, plate)) => plate.main >= bound,
                _ => rect.main >= bound,
            })
    }
}

impl Bar {
    /// Show the run and watch chips `chips`; a chip that came, went or changed
    /// its width lays the bar out again. Reports whether what they say changed.
    pub fn set_chips(&mut self, chips: BarChips) -> bool {
        let shown = self.status.chips.borrow().clone();
        if shown == chips {
            return false;
        }
        let present = |chips: &BarChips| (chips.run.is_some(), chips.watch.is_some());
        let sizes = |chips: &BarChips| [BarChipKind::Run, BarChipKind::Watch].map(|kind| chips.get(kind).map(|chip| chip.size));
        let (moved, relaid) = (present(&shown) != present(&chips), sizes(&shown) != sizes(&chips));
        self.status.chips.replace(chips);
        if moved {
            // The End zone's elements move along: a hover or a press on one
            // of them would name its neighbour.
            let kept = |path: Option<WidgetPath>| path.filter(|path| path.zone != Zone::End);
            self.interaction.hovered = kept(self.interaction.hovered);
            self.interaction.pressed = kept(self.interaction.pressed);
        }
        if relaid {
            let spec = self.spec;
            self.rebuild_zones(&spec);
            self.layout = super::layout::BarLayout::default();
        }
        true
    }

    /// Where the run chip's cell was drawn, when the bar shows one.
    pub fn run_cell(&self) -> Option<LogicalRect> {
        let run = |element: &&super::layout::PlacedElement| matches!(element.kind, ModuleKind::Chip(BarChipKind::Run, _));
        self.layout.elements.iter().find(run).map(|element| element.visual)
    }

    /// Put the chips that show at the head of the End zone's `kinds`.
    pub(super) fn head_chips(chips: &BarChips, kinds: &mut Vec<ModuleKind>) {
        let cells = [BarChipKind::Run, BarChipKind::Watch]
            .into_iter()
            .filter_map(|kind| chips.get(kind).map(|chip| ModuleKind::Chip(kind, chip.size)));
        kinds.splice(0..0, cells);
    }
}
