//! The bars a screen's form makes of its one resolved bar: itself, or, as a
//! dock, two parts. The dock holds Start, the hives and the windows at the
//! bottom; the top bar holds everything else. Each module sits in exactly
//! one part, where the lineup has it. The settings, the undo history and the
//! net read the screen's whole bar; only the bars shown are split. Pure.

// -- Crate Imports --
use super::bars::EffectiveBar;
use crate::config::docking::DockEdge;
use crate::config::look::{BarForm, BarWidth};
use crate::config::screens::{BarModule, BarVisibility};
use crate::config::windows::BarAlignment;

/// The dock's and the top bar's thickness, in DIPs: the dock's holds its
/// plate at every size step, so an app opening never moves the desktop.
const DOCK_THICKNESS: f32 = 88.0;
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

impl BarPart {
    /// Whether this part is where `module` sits.
    fn holds(self, module: BarModule) -> bool {
        let on_dock = matches!(module, BarModule::StartButton | BarModule::Hives | BarModule::Windows);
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

    /// The edge the bar with Start sits on: a dock's is the bottom, whatever
    /// `edge` says.
    pub fn shown_edge(&self) -> DockEdge {
        if self.is_dock_form() { DockEdge::Bottom } else { self.edge }
    }

    /// This bar's `part` of a screen in dock form, drawn as `form`.
    fn part_of(&self, part: BarPart, form: BarForm) -> EffectiveBar {
        let (edge, thickness_logical_pixels, alignment) = match part {
            BarPart::TopBar => (DockEdge::Top, TOP_BAR_THICKNESS, BarAlignment::Left),
            BarPart::Whole | BarPart::Dock => (DockEdge::Bottom, DOCK_THICKNESS, BarAlignment::Centred),
        };
        EffectiveBar {
            part,
            edge,
            form,
            thickness_logical_pixels,
            width: BarWidth::DEFAULT,
            alignment,
            lineup: self.lineup.only(|module| part.holds(module)),
            ..*self
        }
    }
}

/// A screen in dock form shows its bars always, whatever its keys say, so
/// Start counts as reachable. Its edge stays the one its keys give: the
/// settings write that one back, and it applies again under another form.
pub(super) fn settle_dock_form(bar: &mut EffectiveBar) {
    if bar.is_dock_form() {
        bar.pop_out.visibility = BarVisibility::Always;
    }
}

/// The bars shown for the screens' `bars`, in screen order: each enabled one,
/// a dock form's as its dock then its top bar. A dock with nothing on it is
/// left out; the top bar never is.
pub(super) fn shown_bars(bars: &[EffectiveBar]) -> Vec<EffectiveBar> {
    let mut shown = Vec::with_capacity(bars.len());
    for bar in bars.iter().filter(|bar| bar.enabled) {
        if !bar.is_dock_form() {
            shown.push(*bar);
            continue;
        }
        let dock = bar.part_of(BarPart::Dock, BarForm::Islands);
        if BarModule::ALL.into_iter().any(|module| dock.lineup.contains(module)) {
            shown.push(dock);
        }
        shown.push(bar.part_of(BarPart::TopBar, BarForm::Docked));
    }
    shown
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests;
