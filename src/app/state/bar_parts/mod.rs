//! Finding a bar when a screen may have two: a dock and a top bar, each with
//! its own window. Every module sits on one of them, so whatever a person
//! asks for by screen (Start, a window button, the tray) is looked for on
//! the part that shows it. A finder never relies on which part comes first:
//! a bar built again goes last. A screen's only bar answers for all of its
//! modules, shown or not. Pure over `ScreenPart`, so each finder is tested
//! without a window.

// Submodules.
#[cfg(test)]
mod plan_tests;

// -- Crate Imports --
use super::bar_instance::BarInstance;
use super::bar_spec::BarSpec;
use crate::app::windows::shared_order::OrderBar;
use crate::config::{BarModule, BarPart, WindowButtons, WindowScope};
use crate::platform::WindowHandle;

/// A bar as the finders see it.
pub(super) trait ScreenPart {
    fn handle(&self) -> WindowHandle;
    /// The device name of its screen.
    fn device(&self) -> &str;
    fn spec(&self) -> &BarSpec;
}

impl ScreenPart for BarInstance {
    fn handle(&self) -> WindowHandle {
        self.handle
    }

    fn device(&self) -> &str {
        &self.monitor_device_name
    }

    fn spec(&self) -> &BarSpec {
        &self.spec
    }
}

// ###########
// # Finders #
// ###########

/// The bar on the screen of the one at `index` that `wanted` takes, else that
/// one itself.
fn beside(bars: &[impl ScreenPart], index: usize, wanted: impl Fn(&BarSpec) -> bool) -> usize {
    let Some(bar) = bars.get(index).filter(|bar| !wanted(bar.spec())) else {
        return index;
    };
    bars.iter()
        .position(|other| other.device().eq_ignore_ascii_case(bar.device()) && wanted(other.spec()))
        .unwrap_or(index)
}

/// The bar that shows `module` on the screen of the one at `index`, else that
/// one itself.
pub(super) fn part_showing(bars: &[impl ScreenPart], index: usize, module: BarModule) -> usize {
    beside(bars, index, |spec| spec.lineup.contains(module))
}

/// The bar that shows `module` on the screen of the bar `handle`, else that
/// bar itself: a surface opened from one part over a module of the other
/// opens there.
pub(super) fn handle_showing(bars: &[impl ScreenPart], handle: WindowHandle, module: BarModule) -> WindowHandle {
    let index = bars.iter().position(|bar| bar.handle() == handle);
    index.map_or(handle, |index| bars[part_showing(bars, index, module)].handle())
}

/// The bar a new hive's naming popover opens on, asked for from the bar
/// `handle`: the one of that screen that shows hives, else the main screen's,
/// else any that does, else `handle` itself, which shows none.
pub(super) fn hive_host(bars: &[impl ScreenPart], handle: WindowHandle) -> WindowHandle {
    let here = handle_showing(bars, handle, BarModule::Hives);
    bars.iter()
        .filter(|bar| bar.spec().lineup.contains(BarModule::Hives))
        .min_by_key(|bar| (bar.handle() != here, !bar.spec().is_main))
        .map_or(handle, |bar| bar.handle())
}

/// The bar a notice or a chip of the screen of the one at `index` stands by:
/// the top bar when there is one.
pub(super) fn notice_part(bars: &[impl ScreenPart], index: usize) -> usize {
    beside(bars, index, |spec| spec.part == BarPart::TopBar)
}

/// The dock of the screen of the bar at `index`, when it has one.
pub(super) fn dock_part(bars: &[impl ScreenPart], index: usize) -> Option<usize> {
    let dock = beside(bars, index, |spec| spec.part == BarPart::Dock);
    bars.get(dock).filter(|bar| bar.spec().part == BarPart::Dock).map(|_| dock)
}

/// The bar that shows `module` on the screen `device`, else any bar there;
/// `None` when that screen has no bar.
pub(super) fn bar_showing(bars: &[impl ScreenPart], device: &str, module: BarModule) -> Option<usize> {
    let there = bars.iter().position(|bar| bar.device().eq_ignore_ascii_case(device))?;
    Some(part_showing(bars, there, module))
}

/// The bar that shows `module` on the main screen, else any bar there;
/// `None` when the main screen has no bar.
pub(super) fn main_showing(bars: &[impl ScreenPart], module: BarModule) -> Option<usize> {
    let main = bars.iter().position(|bar| bar.spec().is_main)?;
    Some(part_showing(bars, main, module))
}

/// A bar of the main screen, else the first bar; `None` with no bar at all.
/// Which part it is does not matter: `part_showing` or `notice_part` picks.
pub(super) fn main_or_first(bars: &[impl ScreenPart]) -> Option<usize> {
    bars.iter().position(|bar| bar.spec().is_main).or((!bars.is_empty()).then_some(0))
}

/// The device names of the screens with a bar, each once.
pub(super) fn bar_screens(bars: &[impl ScreenPart]) -> Vec<String> {
    let mut screens: Vec<String> = Vec::with_capacity(bars.len());
    for bar in bars {
        if !screens.iter().any(|screen| screen.eq_ignore_ascii_case(bar.device())) {
            screens.push(bar.device().to_owned());
        }
    }
    screens
}

// #################
// # Dragged order #
// #################

/// The bars that hold a dragged order: a top bar lists no windows, and as the
/// main screen's it would answer for the dock beside it.
pub(super) fn order_bars(bars: &[impl ScreenPart]) -> Vec<OrderBar<WindowHandle>> {
    bars.iter()
        .filter(|bar| bar.spec().part != BarPart::TopBar)
        .map(|bar| OrderBar {
            handle: bar.handle(),
            shared: bar.spec().window_scope == WindowScope::AllScreens,
            main: bar.spec().is_main,
        })
        .collect()
}

/// Hand the order of each bar of `gone`, a screen's device name with the bar
/// that left it, to the bar that lists windows there now, unless that one
/// has its own.
pub(super) fn carry_orders(
    gone: &[(String, WindowHandle)],
    bars: &[impl ScreenPart],
    orders: &mut [(WindowHandle, Vec<u64>)],
) {
    for (device, left) in gone {
        let heir = bars
            .iter()
            .find(|bar| bar.spec().part != BarPart::TopBar && bar.device().eq_ignore_ascii_case(device))
            .map(|bar| bar.handle())
            .filter(|heir| !orders.iter().any(|(held, _)| held == heir));
        if let (Some(heir), Some(order)) = (heir, orders.iter_mut().find(|(held, _)| held == left)) {
            order.0 = heir;
        }
    }
}

// ##############
// # Part looks #
// ##############

/// How a bar of `spec` shows its windows, the person having `chosen` how a
/// top or bottom bar does: a dock and a slim side bar show icons alone.
pub(super) fn window_buttons(spec: &BarSpec, chosen: WindowButtons) -> WindowButtons {
    if spec.ui_spec().is_wide() {
        WindowButtons::Labels
    } else if spec.edge.is_horizontal() && spec.part != BarPart::Dock {
        chosen
    } else {
        WindowButtons::Icons
    }
}

impl BarInstance {
    /// Whether a recording shows its red dot here: on every bar but a dock,
    /// whose top bar shows it. Reports whether that changed.
    pub(super) fn show_recording(&mut self, recording: bool) -> bool {
        self.bar.set_recording(recording && self.spec.part != BarPart::Dock)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests;
