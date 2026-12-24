//! The naming popover: a hive's name, colour and mode, over its button. It
//! opens on a hive just made, which Esc and Done both keep (Esc with the
//! name it was made with); "Edit hive..." keeps what it shows and opens the
//! hive in the editor window. Done saves what it shows as one step of the
//! bar's history; a hive that follows the default mode keeps following it
//! unless the person picks the other one. "Icon..." saves what it shows too,
//! then the hive's icon is picked in Start, as a later step.

// -- Crate Imports --
use super::AppState;
use super::hive_flyout_words::{EDIT_HIVE, NAMING_DONE, NAMING_ICON};
use super::hive_state::hive_key;
use super::hive_words::SUGGESTED_NAME;
use crate::config::{HiveMode, HiveRecord};
use crate::platform::{ScreenRectangle, WindowHandle};
use crate::render::theme::OBJECT_COLOURS;
use crate::render::{DpiScale, LogicalRect};
use crate::ui::{FIRST_COLOURS, FlyoutKind, FlyoutRow, MenuAction, WindowButtonHit, WindowFlyout};

impl AppState {
    /// Open the naming popover over `hive`'s button on `bar`; `made` says the
    /// hive was just made, so its name shows selected for typing over.
    pub(super) fn open_naming_popover(&mut self, bar: WindowHandle, hive: &HiveRecord, made: bool) {
        // The hive's own colour first, then Hexway's, then the person's own;
        // the first six show until "More" opens the rest.
        let mut colors: Vec<String> = Vec::new();
        let own = self.settings.effective.look.object_colors.iter().map(|colour| colour.canonical_text());
        let offered = hive
            .appearance
            .color
            .clone()
            .into_iter()
            .chain(OBJECT_COLOURS.iter().map(|(name, _)| (*name).to_owned()))
            .chain(own);
        for color in offered {
            if !colors.iter().any(|kept| kept.eq_ignore_ascii_case(&color)) {
                colors.push(color);
            }
        }
        let more = (colors.len() > FIRST_COLOURS).then_some(false);
        let mode = hive.mode_or(self.settings.effective.hives.default_mode);
        let rows = vec![
            FlyoutRow::name(hive.name_or(self.catalog().text(SUGGESTED_NAME))),
            FlyoutRow::Swatches {
                chosen: hive.appearance.color.is_some().then_some(0),
                colors,
                more,
            },
            FlyoutRow::Mode {
                only_this: mode == HiveMode::OnlyThis,
            },
            FlyoutRow::Action {
                action: MenuAction::HiveIcon,
                label: self.catalog().text(NAMING_ICON).to_owned(),
                note: None,
                separated: true,
                confirm: None,
                access: None,
            },
            FlyoutRow::Action {
                action: MenuAction::EditHive,
                label: self.catalog().text(EDIT_HIVE).to_owned(),
                note: None,
                separated: false,
                confirm: None,
                access: None,
            },
            FlyoutRow::Action {
                action: MenuAction::Done,
                label: self.catalog().text(NAMING_DONE).to_owned(),
                note: None,
                separated: false,
                confirm: None,
                access: None,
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
        let hit = WindowButtonHit::Slot(hive_key(&hive.id));
        self.flyout.anchor = self.bars.iter().find(|instance| instance.handle == bar).and_then(|instance| {
            let scale = DpiScale::from_dots_per_inch(instance.dpi);
            standing_anchor(instance.bar.window_button_rect(hit), (instance.handle.screen_bounds(), instance.band()), scale)
        });
        self.open_flyout(bar, hit, flyout, return_to);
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

/// Where the popover stands on a bar that shows no `button` for the hive, in
/// the DIPs of its `window` at `scale`: at the middle of its `band`, held
/// there while it is up. `None` while the button shows, which it follows.
fn standing_anchor(
    button: Option<LogicalRect>,
    (window, band): (ScreenRectangle, ScreenRectangle),
    scale: DpiScale,
) -> Option<LogicalRect> {
    let middle = |start: i32, end: i32, origin: i32| scale.physical_to_logical(start + end - origin * 2) / 2.0;
    let (x, y) = (middle(band.left, band.right, window.left), middle(band.top, band.bottom, window.top));
    button.is_none().then_some(LogicalRect { left: x, top: y, right: x, bottom: y })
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::standing_anchor;
    use crate::platform::ScreenRectangle;
    use crate::render::{DpiScale, LogicalRect};

    #[test]
    fn the_popover_follows_the_hives_button_and_stands_at_the_bars_middle_without_one() {
        let button = LogicalRect { left: 100.0, top: 0.0, right: 140.0, bottom: 40.0 };
        let (window, scale) = (ScreenRectangle { left: 0, top: 1032, right: 1920, bottom: 1080 }, DpiScale::from_dots_per_inch(96));
        assert_eq!(standing_anchor(Some(button), (window, window), scale), None);
        let middle = LogicalRect { left: 960.0, top: 24.0, right: 960.0, bottom: 24.0 };
        assert_eq!(standing_anchor(None, (window, window), scale), Some(middle));
        // A window 40 DIP past its band of 88, at 150 percent.
        let window = ScreenRectangle { left: 1920, top: 888, right: 4800, bottom: 1080 };
        let band = ScreenRectangle { top: 948, ..window };
        let middle = LogicalRect { left: 960.0, top: 84.0, right: 960.0, bottom: 84.0 };
        assert_eq!(standing_anchor(None, (window, band), DpiScale::from_dots_per_inch(144)), Some(middle), "the band's, in the window's DIPs");
    }
}
