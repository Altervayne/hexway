//! The app's name on a top bar: after the Start button, or in the corner
//! when Start is on the dock. It is as wide as its words, up to the middle a
//! main screen keeps empty, on every screen alike; when nothing else toward
//! the bar's end is left to give way, the name is cut too, down to its
//! chevron alone, which still opens the menu. With no name there is no cell
//! and no gap.

// -- Crate Imports --
use super::Bar;
use super::axis_rect::AxisRect;
use super::layout::{BarLayout, LayoutModule, WidgetPath, Zone};
use super::metrics::{GROUP_GAP, GROUP_PLATE_REACH, RESERVE_HALF, indicator_gap};
use super::plan::{Item, Plan, PlanContext};
use super::spec::ModuleKind;
use crate::render::LogicalRect;
use crate::ui::widgets::{AppName, CHEVRON_ALONE, LEAST_NAME};

/// The gap between what stands at a top bar's start and its middle.
const MIDDLE_GAP: f32 = 12.0;
/// Where the first cell begins on a premium bar with no Start button: its
/// words 8 further in, on the line a Start button's logo holds.
const CORNER: f32 = 10.0;

/// How far along a top bar `length` long what stands at its start may reach,
/// whatever its middle holds: the name, and anything after it.
pub(super) fn start_side_end(length: f32) -> f32 {
    length / 2.0 - RESERVE_HALF - MIDDLE_GAP
}

impl Plan {
    /// Place the app's name of the Start zone's `start` modules after what
    /// already stands there; on the ladder's last step it also keeps clear of
    /// the End zone.
    pub(super) fn place_app_name(&mut self, context: &PlanContext<'_>, start: &[LayoutModule]) {
        let named = start.iter().enumerate().find_map(|(index, module)| match module.kind {
            ModuleKind::AppName(full) => Some((Item { path: WidgetPath { zone: Zone::Start, index, item: 0 }, module: *module }, f32::from(full))),
            _ => None,
        });
        let Some((item, full)) = named else {
            return;
        };
        let spec = context.spec;
        let main = match (self.start_end > 0.0, spec.is_console()) {
            (true, true) => self.start_end + GROUP_GAP,
            (true, false) => self.start_end + indicator_gap(spec),
            (false, true) => context.frame.end_margin,
            (false, false) => CORNER,
        };
        let mut end = start_side_end(context.length);
        if context.last_step {
            end = end.min(self.end_start - GROUP_GAP);
        }
        let room = (end - main).floor();
        let main_length = if room >= LEAST_NAME.min(full) {
            full.min(room)
        } else if room >= CHEVRON_ALONE {
            CHEVRON_ALONE
        } else {
            return;
        };
        let cross = context.element_cross();
        let rect = AxisRect { main, main_length, cross, cross_length: context.frame.element_cross };
        self.push_docked_group(spec, &[(item, rect)], (cross, context.frame.element_cross), GROUP_PLATE_REACH, false);
        self.start_end = rect.main_end();
    }
}

impl Bar {
    /// Show `name`, and its menu `open` or not: a name is measured only when
    /// it is another. Reports whether the bar draws otherwise.
    pub fn follow_app(&mut self, open: bool, name: Option<String>, measure: impl FnOnce(&str) -> f32) -> bool {
        let opened = self.set_app_menu_open(open);
        if self.app_name() == name {
            return opened;
        }
        let measured = name.map(|name| {
            let width = measure(&name);
            AppName::new(name, width)
        });
        self.set_app_name(measured) || opened
    }

    /// Name the app in front on the bar's screen, or nothing: a name of
    /// another width lays the bar out again. Reports whether it changed.
    pub(super) fn set_app_name(&mut self, name: Option<AppName>) -> bool {
        let shown = self.status.app_name.replace(name);
        let now = self.status.app_name.borrow().as_ref().map(|name| name.full);
        if shown == *self.status.app_name.borrow() {
            return false;
        }
        if shown.map(|name| name.full) != now {
            if now.is_none() {
                self.leave_app_name();
            }
            let spec = self.spec;
            self.rebuild_zones(&spec);
            self.layout = BarLayout::default();
        }
        true
    }

    /// The app the bar names now.
    pub fn app_name(&self) -> Option<String> {
        self.status.app_name.borrow().as_ref().map(|name| name.text().to_owned())
    }

    /// Whether the name's menu is open on this bar. Reports a change.
    pub(super) fn set_app_menu_open(&mut self, open: bool) -> bool {
        let changed = std::mem::replace(&mut self.status.app_menu_open, open) != open;
        if changed && !open && self.interaction.pressed == self.app_name_path() {
            // The menu took the pointer: the press it opened on has no release.
            self.interaction.pressed = None;
        }
        changed
    }

    /// What the name's menu stands off, in the bar's DIPs, from the last
    /// frame: the name's cell across the whole band.
    pub fn app_name_anchor(&self) -> Option<LogicalRect> {
        let element = self.layout.elements.iter().find(|element| matches!(element.kind, ModuleKind::AppName(_)))?;
        Some(LogicalRect { top: 0.0, bottom: self.bar_size.height, ..element.visual })
    }

    /// The name's place among the Start zone's widgets.
    fn app_name_path(&self) -> Option<WidgetPath> {
        let index = self.zones[super::zone_index(Zone::Start)].iter().position(|(kind, _)| matches!(kind, ModuleKind::AppName(_)))?;
        Some(WidgetPath { zone: Zone::Start, index, item: 0 })
    }

    /// The name goes: no hover or press may stay on its place.
    fn leave_app_name(&mut self) {
        let path = self.app_name_path();
        self.interaction.hovered = self.interaction.hovered.filter(|hovered| Some(*hovered) != path);
        self.interaction.pressed = self.interaction.pressed.filter(|pressed| Some(*pressed) != path);
    }
}
