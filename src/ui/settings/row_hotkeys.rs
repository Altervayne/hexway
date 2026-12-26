//! The hotkey a row shows and records, and its well with Change, Clear and, for
//! Start's, Try it.

// -- Crate Imports --
use super::SettingsView;
use super::control_size::{HOTKEY_GAP, hotkey_parts};
use super::copy;
use super::layout::RowLayout;
use super::outcome::HotkeyTarget;
use super::row_controls::RowButton;
use super::rows::RowId;
use super::target::Target;
use crate::config::HotkeySetting;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::controls::{ButtonKind, SMALL_BUTTON_HEIGHT, WELL_HEIGHT, WellContent, draw_chord_well, flow};
use crate::ui::copy::chord_keys;

impl SettingsView {
    /// The hotkey a row holds.
    pub(in crate::ui) fn hotkey_of(&self, id: RowId) -> HotkeySetting {
        match id {
            RowId::StartHotkey => self.model.settings.start_hotkey,
            RowId::PutBackHotkey => self.model.settings.hives.put_back_hotkey,
            RowId::QuietHotkey => self.model.settings.quiet.hotkey,
            RowId::TrayHotkey => self.model.settings.tray.hotkey,
            RowId::StepHotkey => self.model.settings.dock.step_hotkey,
            RowId::HistoryHotkey => self.model.settings.history.hotkey,
            RowId::RingHotkey => self.model.settings.ring.hotkey,
            RowId::HiveHotkey(index) => self
                .model
                .hive_hotkeys
                .get(index)
                .map_or(HotkeySetting::Off, |hive| hive.hotkey),
            RowId::Editor(super::editor::EditorRow::Hotkey) => self
                .model
                .editor
                .open_routine()
                .and_then(|routine| routine.keys.value("hotkey"))
                .and_then(|value| HotkeySetting::parse(value).ok())
                .unwrap_or(HotkeySetting::Off),
            _ => super::shortcut_list::hotkey_of(&self.model, id).unwrap_or_else(|| super::screen_tools_rows::hotkey_of(&self.model, id)),
        }
    }

    /// The hotkey a row records.
    pub(in crate::ui) fn hotkey_target(&self, row: RowId) -> Option<HotkeyTarget> {
        match row {
            RowId::StartHotkey => Some(HotkeyTarget::Start),
            RowId::PutBackHotkey => Some(HotkeyTarget::PutBack),
            RowId::QuietHotkey => Some(HotkeyTarget::Quiet),
            RowId::TrayHotkey => Some(HotkeyTarget::Tray),
            RowId::StepHotkey => Some(HotkeyTarget::DockStep),
            RowId::HistoryHotkey => Some(HotkeyTarget::History),
            RowId::RingHotkey => Some(HotkeyTarget::QuickRing),
            RowId::HiveHotkey(index) => self
                .model
                .hive_hotkeys
                .get(index)
                .map(|hive| HotkeyTarget::Hive(hive.id.clone())),
            RowId::Editor(super::editor::EditorRow::Hotkey) => self
                .model
                .editor
                .open_routine()
                .map(|routine| HotkeyTarget::Routine(routine.keys.id.clone())),
            _ => super::shortcut_list::hotkey_target(&self.model, row).or_else(|| super::screen_tools_rows::hotkey_target(row)),
        }
    }

    /// A hotkey's well, then Change and Clear (and Try it for Start's).
    pub(in crate::ui) fn draw_hotkey(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let id = row.spec.id;
        let catalog = self.catalog;
        let parts = hotkey_parts(
            id,
            &|text, style| context.measure_text(text, style).width,
            catalog,
        );
        let boxes = flowed_boxes(&parts, bounds);
        let well = boxes[0];
        let recording = self.capture.filter(|capture| capture.row == id);
        let held: Vec<&str> = recording
            .map(|capture| capture.held_names(catalog))
            .unwrap_or_default();
        let keys = match self.hotkey_of(id) {
            HotkeySetting::Chord(chord) => chord_keys(chord, catalog),
            HotkeySetting::Off => Vec::new(),
        };
        let key_names: Vec<&str> = keys.iter().map(String::as_str).collect();
        let content = match (recording, self.hotkey_of(id)) {
            (Some(_), _) => WellContent::Recording {
                held: &held,
                prompt: catalog.text(copy::RECORDING_PROMPT),
            },
            (None, HotkeySetting::Chord(_)) => WellContent::Keys(&key_names),
            (None, HotkeySetting::Off) => WellContent::Empty(catalog.text(copy::NO_SHORTCUT)),
        };
        draw_chord_well(context, palette, self.style, well, &content, disabled)?;
        let mut buttons = vec![
            (copy::CHANGE, Target::HotkeyChange(id)),
            (copy::CLEAR, Target::HotkeyClear(id)),
        ];
        if id == RowId::StartHotkey {
            buttons.push((copy::TRY_IT, Target::HotkeyTry));
        }
        for ((label, target), part) in buttons.into_iter().zip(&boxes[1..]) {
            let center = (part.top + part.bottom) / 2.0;
            let button = LogicalRect {
                top: center - SMALL_BUTTON_HEIGHT / 2.0,
                bottom: center + SMALL_BUTTON_HEIGHT / 2.0,
                ..*part
            };
            let off = matches!(target, Target::HotkeyClear(_))
                && self.hotkey_of(id) == HotkeySetting::Off;
            let button_style = RowButton {
                label: catalog.text(label),
                target,
                kind: ButtonKind::Plain,
                disabled: disabled || off,
            };
            self.draw_row_button(context, palette, button, button_style)?;
        }
        Ok(())
    }
}

/// The boxes of a hotkey row's parts of `widths`, flowed into lines within
/// `bounds`, each line a well high.
fn flowed_boxes(widths: &[f32], bounds: LogicalRect) -> Vec<LogicalRect> {
    let mut boxes = Vec::new();
    for (line_index, line) in flow(widths, HOTKEY_GAP, bounds.width())
        .into_iter()
        .enumerate()
    {
        let top = bounds.top + line_index as f32 * (WELL_HEIGHT + HOTKEY_GAP);
        let mut left = bounds.left;
        for width in &widths[line] {
            boxes.push(LogicalRect {
                left,
                top,
                right: left + width,
                bottom: top + WELL_HEIGHT,
            });
            left += width + HOTKEY_GAP;
        }
    }
    boxes
}
