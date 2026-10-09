//! The naming popover: a hive's name, colour and mode, over its button. It
//! opens on a hive just made, which Esc and Done both keep (Esc with the
//! name it was made with), and from "Edit hive...", where Esc changes
//! nothing. Done saves what it shows as one step of the bar's history; a
//! hive that follows the default mode keeps following it unless the person
//! picks the other one.

// -- Crate Imports --
use super::AppState;
use super::hive_flyout_words::NAMING_DONE;
use super::hive_state::hive_key;
use super::hive_words::SUGGESTED_NAME;
use crate::config::{HiveMode, HiveRecord};
use crate::platform::WindowHandle;
use crate::render::theme::OBJECT_COLOURS;
use crate::ui::{FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit, WindowFlyout};

/// How many colours the popover offers.
const COLOURS_OFFERED: usize = 6;

impl AppState {
    /// Open the naming popover over `hive`'s button on `bar`; `made` says the
    /// hive was just made, so its name shows selected for typing over.
    pub(super) fn open_naming_popover(&mut self, bar: WindowHandle, hive: &HiveRecord, made: bool) {
        let mut colors: Vec<String> = Vec::new();
        if let Some(color) = &hive.appearance.color {
            colors.push(color.clone());
        }
        for (name, _) in OBJECT_COLOURS {
            if colors.len() == COLOURS_OFFERED {
                break;
            }
            if !colors.iter().any(|color| color.eq_ignore_ascii_case(name)) {
                colors.push((*name).to_owned());
            }
        }
        let mode = hive.mode_or(self.settings.effective.hives.default_mode);
        let rows = vec![
            FlyoutRow::Name {
                text: hive.name_or(self.catalog().text(SUGGESTED_NAME)).to_owned(),
                fresh: true,
            },
            FlyoutRow::Swatches {
                chosen: hive.appearance.color.is_some().then_some(0),
                colors,
            },
            FlyoutRow::Mode {
                only_this: mode == HiveMode::OnlyThis,
            },
            FlyoutRow::Action {
                action: MenuAction::Done,
                label: self.catalog().text(NAMING_DONE).to_owned(),
                note: None,
                separated: true,
                confirm: None,
            },
        ];
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::Naming, rows, style, Some(0), self.catalog())
            .naming(&hive.id);
        let return_to = if made {
            self.windows.model.active().map(|entry| entry.window())
        } else {
            self.flyout.return_to
        };
        self.open_flyout(
            bar,
            WindowButtonHit::Slot(hive_key(&hive.id)),
            flyout,
            return_to,
        );
    }

    /// The naming popover's Done: save what it shows.
    pub(super) fn finish_naming(&mut self) {
        let Some(flyout) = &self.flyout.flyout else {
            return;
        };
        let (name, color, only_this) = (
            flyout.form_name().unwrap_or_default(),
            flyout.chosen_color(),
            flyout.chosen_only_this(),
        );
        let hive = flyout.hive().and_then(|id| self.hive_named(id));
        self.close_flyout(true);
        let Some(hive) = hive else {
            return;
        };
        let shown = hive.mode_or(self.settings.effective.hives.default_mode);
        let mode = chosen_mode(hive.mode, shown, only_this);
        let unchanged = name == hive.name_or(self.catalog().text(SUGGESTED_NAME))
            && color.as_deref() == hive.appearance.color.as_deref()
            && mode.is_none();
        if !unchanged {
            self.apply_hive_look(&hive, &name, color.as_deref(), mode);
        }
    }
}

/// The mode Done writes: `None` while what the popover shows is what the hive
/// has, `written` its own mode and `shown` the one it was opened with, so a
/// hive with no mode of its own gets one only when the person picks it.
pub(super) fn chosen_mode(
    written: Option<HiveMode>,
    shown: HiveMode,
    only_this: Option<bool>,
) -> Option<HiveMode> {
    let chosen = match only_this? {
        true => HiveMode::OnlyThis,
        false => HiveMode::OnTop,
    };
    (chosen != written.unwrap_or(shown)).then_some(chosen)
}
