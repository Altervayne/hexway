//! What the Screens page's rows show for the selected screen, and the change
//! each choice makes there: a bar on or off, an edge, a size, a form, the
//! content and a custom bar's modules, which windows it lists. A change that
//! would leave no bar, or no Start button on any bar, is held back with the
//! reason, and a choice that changes nothing makes no change.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::dock_rows::waits_on_dock;
use super::model::ScreenLine;
use super::outcome::{SettingsAction, StepRow};
use super::rows::{Control, RowId, spec_of};
use super::screen_rows::inherits;
use super::screen_text::{modules_as, others_show_start, screen_hold};
use super::values::ALIGNMENTS;
use crate::config::{
    BarEdit, BarForm, BarKey, BarModule, BarProfile, BarVisibility, BarWidth, DockEdge,
    HiddenLook, IslandsReveal, WindowScope,
};
use crate::locale::TextKey;
use crate::ui::copy::Phrase;

const THICKNESSES: [u32; 3] = [32, 40, 48];
const WIDTHS: [BarWidth; 2] = [BarWidth::Slim, BarWidth::Wide];
const FORMS: [BarForm; 3] = [BarForm::Docked, BarForm::Islands, BarForm::Dock];
const PROFILES: [BarProfile; 5] = [
    BarProfile::Main,
    BarProfile::SameAsMain,
    BarProfile::Secondary,
    BarProfile::Minimal,
    BarProfile::Custom,
];
const VISIBILITIES: [BarVisibility; 2] = [BarVisibility::Always, BarVisibility::PopOut];
const REVEAL_DELAYS: [u32; 5] = [0, 150, 300, 500, 1000];
const HIDE_DELAYS: [u32; 3] = [250, 500, 1000];
const HIDDEN_LOOKS: [HiddenLook; 2] = [HiddenLook::Line, HiddenLook::Nothing];
const ISLANDS_REVEALS: [IslandsReveal; 2] = [IslandsReveal::Together, IslandsReveal::Each];
const SCOPES: [WindowScope; 3] = [
    WindowScope::ThisScreen,
    WindowScope::AllScreens,
    WindowScope::MainAndThis,
];

/// An edge's name, as the cross and a step say it.
pub fn edge_name(edge: DockEdge) -> TextKey {
    match edge {
        DockEdge::Top => copy::EDGE_TOP,
        DockEdge::Bottom => copy::EDGE_BOTTOM,
        DockEdge::Left => copy::EDGE_LEFT,
        DockEdge::Right => copy::EDGE_RIGHT,
    }
}

/// A content's name, as a step says it.
pub(in crate::ui) fn profile_name(profile: BarProfile) -> TextKey {
    let index = PROFILES.iter().position(|candidate| *candidate == profile);
    copy::CONTENT_NAMES[index.unwrap_or(2)]
}

/// The option `None` or `value` is among `values`, after "General".
fn own_or_same<Value: PartialEq>(values: &[Value], value: Option<&Value>) -> Option<usize> {
    match value {
        None => Some(0),
        Some(value) => values
            .iter()
            .position(|candidate| candidate == value)
            .map(|index| index + 1),
    }
}

impl SettingsView {
    /// The option `id` shows as chosen for the selected screen.
    pub(in crate::ui) fn screen_chosen(&self, id: RowId) -> Option<usize> {
        let line = self.model.screens.get(self.selected_screen())?;
        let written = &line.written;
        match id {
            RowId::ScreenThickness => own_or_same(
                &THICKNESSES,
                written
                    .thickness_logical_pixels
                    .map(|value| value.round() as u32)
                    .as_ref(),
            ),
            RowId::ScreenWidth => own_or_same(&WIDTHS, written.width.as_ref()),
            RowId::ScreenForm => own_or_same(&FORMS, written.form.as_ref()),
            RowId::ScreenAlignment => own_or_same(&ALIGNMENTS, written.alignment.as_ref()),
            RowId::ScreenWindows => own_or_same(&SCOPES, written.window_scope.as_ref()),
            RowId::ScreenContent => PROFILES
                .iter()
                .position(|profile| *profile == line.bar.profile),
            RowId::ScreenVisibility if line.taskbar_edges.contains(&line.bar.shown_edge()) => Some(0),
            RowId::ScreenVisibility => VISIBILITIES
                .iter()
                .position(|visibility| *visibility == line.bar.pop_out.visibility),
            RowId::RevealDelay => own_or_same(&REVEAL_DELAYS, line.bar.pop_out.reveal_delay_ms.as_ref()),
            RowId::HideDelay => HIDE_DELAYS
                .iter()
                .position(|delay| *delay == line.bar.pop_out.hide_delay_ms),
            RowId::HiddenLook => HIDDEN_LOOKS
                .iter()
                .position(|look| *look == line.bar.pop_out.hidden_look),
            RowId::IslandsReveal => ISLANDS_REVEALS
                .iter()
                .position(|reveal| *reveal == line.bar.pop_out.islands_reveal),
            _ => None,
        }
    }

    /// Whether `id`'s switch or checkbox is on for the selected screen.
    pub(in crate::ui) fn screen_toggled(&self, id: RowId) -> bool {
        let Some(line) = self.model.screens.get(self.selected_screen()) else {
            return false;
        };
        match id {
            RowId::ScreenBar => line.bar.enabled,
            RowId::ScreenModule(module) => line.bar.lineup.contains(module),
            RowId::CorridorOnLine => line.bar.pop_out.corridor_on_line,
            RowId::AttentionReveal => line.bar.pop_out.attention_reveal,
            RowId::KeepStatusVisible => line.bar.pop_out.keep_status_visible,
            _ => false,
        }
    }

    /// The change choosing option `index` of `id` makes on the selected
    /// screen, if it changes anything, or why it may not be made.
    pub(in crate::ui) fn screen_option(
        &self,
        id: RowId,
        index: usize,
    ) -> Option<Result<SettingsAction, Phrase>> {
        if self.screen_chosen(id) == Some(index) {
            return None;
        }
        let screen = self.selected_screen();
        if waits_on_dock(&self.model, screen, id) {
            return Some(Err(Phrase::new(copy::NOT_USED_IN_DOCK)));
        }
        let line = self.model.screens.get(screen)?;
        let own = |index: usize| index.checked_sub(1);
        let edit = match id {
            RowId::ScreenThickness => BarEdit::Thickness(match own(index) {
                Some(at) => Some(*THICKNESSES.get(at)?),
                None => None,
            }),
            RowId::ScreenWidth => BarEdit::Width(match own(index) {
                Some(at) => Some(*WIDTHS.get(at)?),
                None => None,
            }),
            RowId::ScreenForm => BarEdit::Form(match own(index) {
                Some(at) => Some(*FORMS.get(at)?),
                None => None,
            }),
            RowId::ScreenAlignment => BarEdit::Alignment(match own(index) {
                Some(at) => Some(*ALIGNMENTS.get(at)?),
                None => None,
            }),
            RowId::ScreenWindows => BarEdit::WindowScope(match own(index) {
                Some(at) => Some(*SCOPES.get(at)?),
                None => None,
            }),
            RowId::ScreenVisibility => BarEdit::Visibility(*VISIBILITIES.get(index)?),
            RowId::RevealDelay => BarEdit::RevealDelay(match own(index) {
                Some(at) => Some(*REVEAL_DELAYS.get(at)?),
                None => None,
            }),
            RowId::HideDelay => BarEdit::HideDelay(*HIDE_DELAYS.get(index)?),
            RowId::HiddenLook => BarEdit::HiddenLook(*HIDDEN_LOOKS.get(index)?),
            RowId::IslandsReveal => BarEdit::IslandsReveal(*ISLANDS_REVEALS.get(index)?),
            RowId::ScreenContent => {
                let profile = *PROFILES.get(index)?;
                let keeps_start = modules_as(&self.model, line, profile)
                    .contains(BarModule::StartButton)
                    || others_show_start(&self.model, screen);
                if !keeps_start {
                    return Some(Err(Phrase::new(copy::START_STAYS)));
                }
                BarEdit::Profile(profile)
            }
            _ => return None,
        };
        let spec = spec_of(id)?;
        let choice = match (id, spec.control) {
            (RowId::ScreenContent, _) => profile_name(*PROFILES.get(index)?),
            (_, Control::Segmented(labels) | Control::Radio(labels)) => *labels.get(index)?,
            _ => return None,
        };
        let label = match own(index) {
            None if inherits(id) => Phrase::new(copy::STEP_SCREEN_GENERAL),
            _ => Phrase::new(copy::STEP_SCREEN_CHOICE).with_copy("choice", choice),
        }
        .with_copy("setting", spec.step?)
        .with("number", line.number.to_string());
        Some(Ok(self.screen_action(line, edit, label, Some(id))))
    }

    /// The change flipping `id`'s switch or checkbox makes on the selected
    /// screen, or why it may not be made.
    pub(in crate::ui) fn screen_toggle(&self, id: RowId) -> Option<Result<SettingsAction, Phrase>> {
        let screen = self.selected_screen();
        let line = self.model.screens.get(screen)?;
        if let Some(reason) = screen_hold(&self.model, screen, id) {
            return Some(Err(Phrase::new(reason)));
        }
        let on = !self.screen_toggled(id);
        let number = line.number.to_string();
        let (edit, label) = match id {
            RowId::ScreenBar => {
                let step = if on {
                    copy::STEP_BAR_SHOWN
                } else {
                    copy::STEP_BAR_HIDDEN
                };
                (BarEdit::Enabled(on), Phrase::new(step).with("number", number))
            }
            RowId::ScreenModule(module) => {
                let step = if on {
                    copy::STEP_SCREEN_ON
                } else {
                    copy::STEP_SCREEN_OFF
                };
                let label = Phrase::new(step)
                    .with_copy("setting", spec_of(id)?.step?)
                    .with("number", number);
                (BarEdit::Module(module, on), label)
            }
            RowId::CorridorOnLine | RowId::AttentionReveal | RowId::KeepStatusVisible => {
                let step = if on {
                    copy::STEP_SCREEN_ON
                } else {
                    copy::STEP_SCREEN_OFF
                };
                let label = Phrase::new(step)
                    .with_copy("setting", spec_of(id)?.step?)
                    .with("number", number);
                let edit = match id {
                    RowId::CorridorOnLine => BarEdit::CorridorOnLine(on),
                    RowId::AttentionReveal => BarEdit::AttentionReveal(on),
                    _ => BarEdit::KeepStatusVisible(on),
                };
                (edit, label)
            }
            _ => return None,
        };
        Some(Ok(self.screen_action(line, edit, label, Some(id))))
    }

    /// The change moving screen `screen`'s bar to `edge`, if it moves, or
    /// why it may not.
    pub(in crate::ui) fn edge_action(
        &self,
        screen: usize,
        edge: DockEdge,
    ) -> Option<Result<SettingsAction, Phrase>> {
        let line = self.model.screens.get(screen)?;
        if line.bar.edge == edge {
            return None;
        }
        if let Some(reason) = screen_hold(&self.model, screen, RowId::ScreenEdge) {
            return Some(Err(Phrase::new(reason)));
        }
        let settings = &self.model.settings;
        let lock = match settings.screen_lock(BarKey::Edge, &line.device_name) {
            Some(lock) => Some(lock.text()),
            None => BarKey::Edge
                .singleton()
                .and_then(|key| settings.lock(key))
                .map(|lock| lock.text()),
        };
        if let Some(lock) = lock {
            return Some(Err(Phrase::new(copy::SET_IN_CONFIG_BY_LINE).with("line", lock)));
        }
        let label = Phrase::new(copy::STEP_SCREEN_CHOICE)
            .with_copy("setting", copy::SCREEN_EDGE.step?)
            .with_copy("choice", edge_name(edge))
            .with("number", line.number.to_string());
        Some(Ok(self.screen_action(
            line,
            BarEdit::Edge(edge),
            label,
            Some(RowId::ScreenEdge),
        )))
    }

    fn screen_action(
        &self,
        line: &ScreenLine,
        edit: BarEdit,
        label: Phrase,
        coalesce: Option<RowId>,
    ) -> SettingsAction {
        SettingsAction::ScreenEdit {
            device_name: line.device_name.clone(),
            edit,
            label,
            coalesce: coalesce.map(StepRow),
        }
    }
}

