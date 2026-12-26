//! The menus of the app a top bar names, after its name: as many entries of
//! its own menu bar as stand before the bar's middle, from the first on, and
//! a double arrow for the rest. They are there only beside a whole name; a
//! bar with no room even for the double arrow shows the name alone.

#[cfg(test)]
mod app_entries_tests;

// -- Crate Imports --
use super::Bar;
use super::layout::{BarLayout, LayoutModule, WidgetPath, Zone};
use super::metrics::RESERVE_HALF;
use super::plan::Item;
use super::spec::ModuleKind;
use crate::render::{LogicalRect, TextStyle};
use crate::ui::widget::AppMenuPart;
use crate::ui::widgets::AppEntries;

/// Half of what a submenu keeps clear of around the bar's middle, in DIPs.
const NOTCH_CLEAR: f32 = RESERVE_HALF + 8.0;

/// The modules of `entries`: each entry's, then the double arrow's.
pub(super) fn entry_kinds(entries: &AppEntries) -> Vec<ModuleKind> {
    let Some((rooms, rest)) = entries.rooms() else {
        return Vec::new();
    };
    let cells = (0..=u8::MAX).zip(rooms).map(|(slot, room)| ModuleKind::AppEntry(slot, room));
    cells.chain([ModuleKind::AppRest(rest)]).collect()
}

/// What of the app an element is, if it opens one of its menus.
pub(super) fn part_of(kind: ModuleKind) -> Option<AppMenuPart> {
    match kind {
        ModuleKind::AppName(_) => Some(AppMenuPart::Name),
        ModuleKind::AppEntry(slot, _) => Some(AppMenuPart::Entry(slot)),
        ModuleKind::AppRest(_) => Some(AppMenuPart::Rest),
        _ => None,
    }
}

/// The cells of the Start zone's `start` modules that fit in `room`, each with
/// its length: every entry, or the first ones and the double arrow. None when
/// there is no entry, or not even room for the double arrow.
pub(super) fn cells_within(start: &[LayoutModule], room: f32) -> Vec<(Item, f32)> {
    let of = |wanted: fn(ModuleKind) -> Option<u16>| {
        let modules = start.iter().enumerate();
        modules.filter_map(move |(index, module)| {
            let length = f32::from(wanted(module.kind)?);
            Some((Item { path: WidgetPath { zone: Zone::Start, index, item: 0 }, module: *module }, length))
        })
    };
    let entries: Vec<_> = of(|kind| if let ModuleKind::AppEntry(_, room) = kind { Some(room) } else { None }).collect();
    if entries.iter().map(|(_, length)| length).sum::<f32>() <= room {
        return entries;
    }
    let rest = of(|kind| if let ModuleKind::AppRest(room) = kind { Some(room) } else { None }).next();
    let Some((rest, arrow)) = rest.filter(|(_, arrow)| *arrow <= room) else {
        return Vec::new();
    };
    let mut left = room - arrow;
    let fitting = entries.into_iter().take_while(|(_, length)| {
        left -= length;
        left >= 0.0
    });
    fitting.chain([(rest, arrow)]).collect()
}

impl Bar {
    /// Show the entries `words` of the menu bar of the app in front, or none:
    /// they are measured only when they are others. Reports whether the bar
    /// draws otherwise.
    pub fn follow_app_entries(&mut self, words: Vec<String>, measure: impl Fn(&str, TextStyle) -> f32) -> bool {
        if self.status.app_entries.borrow().say(&words) {
            return false;
        }
        self.status.app_entries.replace(AppEntries::new(words, measure));
        // No hover or press may stay on a place that now holds another entry.
        let stays = |path: &WidgetPath, bar: &Bar| !matches!(bar.app_part_at(*path), Some(AppMenuPart::Entry(_) | AppMenuPart::Rest));
        self.interaction.hovered = self.interaction.hovered.filter(|path| stays(path, self));
        self.interaction.pressed = self.interaction.pressed.filter(|path| stays(path, self));
        let spec = self.spec;
        self.rebuild_zones(&spec);
        self.layout = BarLayout::default();
        true
    }

    /// What opens a menu of the app at `path`.
    fn app_part_at(&self, path: WidgetPath) -> Option<AppMenuPart> {
        let (kind, _) = self.zones[super::zone_index(path.zone)].get(path.index)?;
        part_of(*kind)
    }

    /// Whether a press on what opens a menu of the app is under way.
    pub(super) fn app_part_pressed(&self) -> bool {
        self.interaction.pressed.is_some_and(|path| self.app_part_at(path).is_some())
    }

    /// The part under the pointer that opens a menu of the app.
    pub fn hovered_app_part(&self) -> Option<AppMenuPart> {
        self.app_part_at(self.interaction.hovered?)
    }

    /// The app's own entries as the last frame shows them, in their order, the
    /// double arrow last.
    pub fn app_entries_shown(&self) -> Vec<AppMenuPart> {
        let parts = self.layout.elements.iter().filter_map(|element| part_of(element.kind));
        parts.filter(|part| *part != AppMenuPart::Name).collect()
    }

    /// Where the notch of the bar's middle starts and ends, its shoulders in it,
    /// in the bar's DIPs: no submenu runs under it. None on a bar without one.
    pub fn notch_span(&self) -> Option<[f32; 2]> {
        let middle = self.bar_size.width / 2.0;
        self.spec.reserved_middle.then_some([middle - NOTCH_CLEAR, middle + NOTCH_CLEAR])
    }

    /// What the menu of `part` stands off, in the bar's DIPs, from the last
    /// frame: its cell across the whole band.
    pub fn app_part_anchor(&self, part: AppMenuPart) -> Option<LogicalRect> {
        let element = self.layout.elements.iter().find(|element| part_of(element.kind) == Some(part))?;
        Some(LogicalRect { top: 0.0, bottom: self.bar_size.height, ..element.visual })
    }
}
