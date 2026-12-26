//! Building a bar's widgets: one per element its lineup draws, each sharing
//! the bar's state it reads (the samples, the clock's state, the Start
//! button's attention count and picture, the status elements' state).

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// -- Crate Imports --
use super::record_dot::RecordDotCell;
use super::spec::{BarSpec, ModuleKind};
use super::tray::{TrayCell, TrayChevron};
use super::{clock_state, module_order, status_state};
use crate::ui::widget::Widget;
use crate::ui::widgets::{
    AppEntryCell, AppNameCell, BarChipCell, Bell, Clock, ClockReading, HistoryButton, Indicator, MediaChip, StartButton, StartPicture, StatusCluster,
    Telemetry, TelemetryCells, WorldClocks,
};

/// Each zone's widgets for what `spec` shows, in its lineup's order, drawing
/// from the bar's shared samples, the clock's state and the Start button's
/// attention count and picture. A module with no widget yet is skipped.
/// While a recording runs, its red dot opens the End zone, whatever the
/// lineup.
pub(super) fn build_zones(
    spec: &BarSpec,
    telemetry: &TelemetryCells,
    clock: (&Rc<Cell<Option<ClockReading>>>, &clock_state::ClockState),
    start: (&Rc<Cell<usize>>, &Rc<RefCell<Option<StartPicture>>>),
    status: &status_state::StatusState,
) -> [Vec<(ModuleKind, Box<dyn Widget>)>; 3] {
    let (reading, state) = clock;
    let indicators = status.indicators.borrow().kinds();
    let tray = status.tray.borrow().on_bar.len();
    let tray = (!status.tray.borrow().is_empty()).then_some(tray);
    let mut drawn = module_order::drawn_kinds(&spec.lineup, state.world_count(), &indicators, tray);
    if status.record_dot.shows() {
        drawn[2].1.insert(0, ModuleKind::RecordingDot);
    }
    super::Bar::head_chips(&status.chips.borrow(), &mut drawn[2].1);
    if spec.is_top_bar() {
        super::top_bar::clock_last(&mut drawn[2].1);
        let named = status.app_name.borrow().as_ref().map(|name| ModuleKind::AppName(name.full));
        let entries = named.is_some().then(|| super::app_entries::entry_kinds(&status.app_entries.borrow()));
        drawn[0].1.extend(named.into_iter().chain(entries.into_iter().flatten()));
    }
    drawn.map(|(_, kinds)| {
        kinds
            .into_iter()
            .filter_map(|kind| {
                let widget: Box<dyn Widget> = match kind {
                    ModuleKind::StartButton => {
                        Box::new(StartButton::new(Rc::clone(start.0), Rc::clone(start.1), Rc::clone(&status.logo)))
                    }
                    ModuleKind::Telemetry => Box::new(Telemetry::new(telemetry.clone())),
                    ModuleKind::Clock => {
                        Box::new(Clock::new(Rc::clone(reading), Rc::clone(&state.next_event)))
                    }
                    ModuleKind::WorldClocks(_) => Box::new(WorldClocks::new(Rc::clone(&state.world))),
                    ModuleKind::QuickSettings => Box::new(StatusCluster::new(Rc::clone(&status.cluster))),
                    ModuleKind::Media => Box::new(MediaChip::new(Rc::clone(&status.media))),
                    ModuleKind::Bell => Box::new(Bell::new(Rc::clone(&status.quiet))),
                    ModuleKind::History => Box::new(HistoryButton::new(Rc::clone(&status.history_unseen))),
                    ModuleKind::Indicator(kind) => Box::new(Indicator::new(kind, Rc::clone(&status.indicators))),
                    ModuleKind::TrayChevron => Box::new(TrayChevron::new(Rc::clone(&status.tray))),
                    ModuleKind::TrayIcon(slot) => Box::new(TrayCell::new(usize::from(slot), Rc::clone(&status.tray))),
                    ModuleKind::RecordingDot => Box::new(RecordDotCell),
                    ModuleKind::Chip(kind, _) => Box::new(BarChipCell::new(kind, Rc::clone(&status.chips))),
                    ModuleKind::AppName(_) => Box::new(AppNameCell::new(Rc::clone(&status.app_name))),
                    ModuleKind::AppEntry(..) | ModuleKind::AppRest(_) => {
                        Box::new(AppEntryCell::new(super::app_entries::part_of(kind)?, Rc::clone(&status.app_entries)))
                    }
                    _ => return None,
                };
                Some((kind, widget))
            })
            .collect()
    })
}
