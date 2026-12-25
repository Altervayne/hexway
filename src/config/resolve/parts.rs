//! The bars a screen's form makes of its one resolved bar: itself, or, as a
//! dock, two parts. The dock holds the hives and the windows at the bottom,
//! the top bar everything else, and Start sits on the one `[dock] start`
//! names. Each module sits in exactly one part, where the lineup has it. The
//! settings, the undo history and the net read the screen's whole bar; only
//! the bars shown are split. Pure.

// -- Crate Imports --
use super::bars::EffectiveBar;
use crate::config::docking::DockEdge;
use crate::config::look::{BarForm, BarWidth, DockRoom, DockStart, EffectiveDock};
use crate::config::screens::{BarModule, BarVisibility, IslandsReveal};
use crate::config::windows::BarAlignment;

/// The top bar's thickness, in DIPs.
const TOP_BAR_THICKNESS: f32 = 32.0;

/// Which bar of its screen a bar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPart {
    /// The screen's only bar.
    Whole,
    /// The row of apps of a screen in dock form.
    Dock,
    /// The strip along the top of a screen in dock form.
    TopBar,
}

/// How the two parts of a screen in dock form stand, for what weighs the
/// screen's one bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DockStand {
    /// Whether the dock leaves the screen at times. The top bar never does.
    pub hides: bool,
    /// The dock's thickness, in DIPs: the same at every size step of its
    /// icons, so an app opening never moves the desktop.
    pub band: f32,
    /// The part Start sits on.
    pub start: DockStart,
}

impl DockStand {
    /// Any other form's: nothing to weigh.
    pub(super) const NONE: DockStand = DockStand { hides: false, band: DockRoom::Stays.band(), start: DockStart::Dock };
}

impl BarPart {
    /// Whether this part is where `module` sits, with Start where `start` says.
    fn holds(self, module: BarModule, start: DockStart) -> bool {
        let on_dock = match module {
            BarModule::StartButton => start == DockStart::Dock,
            BarModule::Hives | BarModule::Windows => true,
            _ => false,
        };
        match self {
            BarPart::Whole => true,
            BarPart::Dock => on_dock,
            BarPart::TopBar => !on_dock,
        }
    }
}

impl EffectiveBar {
    /// Whether the screen shows a dock and a top bar in place of one bar.
    pub fn is_dock_form(&self) -> bool {
        self.form == BarForm::Dock
    }

    /// The edge the screen's bar shows on: a dock's is the bottom, whatever
    /// `edge` says.
    pub fn shown_edge(&self) -> DockEdge {
        if self.is_dock_form() { DockEdge::Bottom } else { self.edge }
    }

    /// This bar's `part` of a screen in dock form, drawn as `form`, with Start
    /// where `start` says.
    fn part_of(&self, part: BarPart, form: BarForm, start: DockStart) -> EffectiveBar {
        let (edge, thickness_logical_pixels, alignment) = match part {
            BarPart::TopBar => (DockEdge::Top, TOP_BAR_THICKNESS, BarAlignment::Left),
            BarPart::Whole | BarPart::Dock => (DockEdge::Bottom, self.dock.band, BarAlignment::Centred),
        };
        // A dock comes and goes as one, and carries no status to keep out.
        let mut pop_out = self.pop_out;
        if part == BarPart::Dock && self.dock.hides {
            pop_out.visibility = BarVisibility::PopOut;
            pop_out.islands_reveal = IslandsReveal::Together;
            pop_out.keep_status_visible = false;
        }
        EffectiveBar {
            part,
            edge,
            form,
            thickness_logical_pixels,
            width: BarWidth::DEFAULT,
            alignment,
            lineup: self.lineup.only(|module| part.holds(module, start)),
            pop_out,
            ..*self
        }
    }
}

/// A screen in dock form takes how it comes and goes from `dock`, whatever
/// its own visibility says. Its edge stays the one its keys give: the
/// settings write that one back, and it applies again under another form.
pub(super) fn settle_dock_form(bar: &mut EffectiveBar, dock: &EffectiveDock) {
    if bar.is_dock_form() {
        bar.pop_out.visibility = BarVisibility::Always;
        bar.dock = DockStand { hides: dock.room.hides(), band: dock.room.band(), start: dock.start };
    }
}

/// The bars shown for the screens' `bars`, in screen order: each enabled one,
/// a dock form's as its dock then its top bar. A dock with nothing on it is
/// left out; the top bar never is.
pub(super) fn shown_bars(bars: &[EffectiveBar], start: DockStart) -> Vec<EffectiveBar> {
    let mut shown = Vec::with_capacity(bars.len());
    for bar in bars.iter().filter(|bar| bar.enabled) {
        if !bar.is_dock_form() {
            shown.push(*bar);
            continue;
        }
        let dock = bar.part_of(BarPart::Dock, BarForm::Islands, start);
        if BarModule::ALL.into_iter().any(|module| dock.lineup.contains(module)) {
            shown.push(dock);
        }
        shown.push(bar.part_of(BarPart::TopBar, BarForm::Docked, start));
    }
    shown
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests;
