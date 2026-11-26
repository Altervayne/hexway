//! The richer controls a few rows draw: the field a thickness of its own is
//! typed in, the accent swatches, and a hotkey's well with Change, Clear and,
//! for Start's, Try it.

// -- Crate Imports --
use super::outcome::HotkeyTarget;
use super::SettingsView;
use super::control_size::{HOTKEY_GAP, THICKNESS_FIELD_WIDTH, accent_cells, hotkey_parts};
use super::copy;
use super::layout::RowLayout;
use super::row_controls::RowButton;
use super::rows::RowId;
use super::target::Target;
use super::values::custom_thickness;
use crate::config::{AccentSeed, CuratedAccent, HotkeySetting};
use crate::locale::TextKey;
use crate::render::theme::{AccentPreset, Palette};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{
    ButtonKind, FIELD_HEIGHT, FieldLook, SMALL_BUTTON_HEIGHT, Swatch, SwatchFill, WELL_HEIGHT, WellContent,
    draw_chord_well, draw_swatches, draw_text_field, flow, swatch_cells,
};
use crate::ui::copy::chord_keys;

/// The curated accents, in the order the swatches show them.
pub(in crate::ui) const ACCENTS: [(CuratedAccent, AccentPreset, TextKey); 6] = [
    (
        CuratedAccent::Corridor,
        AccentPreset::Corridor,
        copy::ACCENT_CORRIDOR,
    ),
    (
        CuratedAccent::Signal,
        AccentPreset::Signal,
        copy::ACCENT_SIGNAL,
    ),
    (CuratedAccent::Ion, AccentPreset::Ion, copy::ACCENT_ION),
    (
        CuratedAccent::Verdant,
        AccentPreset::Verdant,
        copy::ACCENT_VERDANT,
    ),
    (
        CuratedAccent::Nebula,
        AccentPreset::Nebula,
        copy::ACCENT_NEBULA,
    ),
    (CuratedAccent::Mono, AccentPreset::Mono, copy::ACCENT_MONO),
];

impl SettingsView {
    /// The hotkey a row holds.
    pub(in crate::ui) fn hotkey_of(&self, id: RowId) -> HotkeySetting {
        match id {
            RowId::StartHotkey => self.model.settings.start_hotkey,
            RowId::PutBackHotkey => self.model.settings.hives.put_back_hotkey,
            RowId::QuietHotkey => self.model.settings.quiet.hotkey,
            RowId::TrayHotkey => self.model.settings.tray.hotkey,
            RowId::HistoryHotkey => self.model.settings.history.hotkey,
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
            RowId::HistoryHotkey => Some(HotkeyTarget::History),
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

    /// The custom accent as written, when the accent is one.
    pub(in crate::ui) fn custom_accent_text(&self) -> String {
        match self.model.settings.look.accent {
            seed @ AccentSeed::Custom { .. } => seed.canonical_text(),
            AccentSeed::Curated(_) => String::new(),
        }
    }

    /// The swatch the accent is: a curated one's place, or Custom's.
    pub(in crate::ui) fn chosen_swatch(&self) -> usize {
        match self.model.settings.look.accent {
            AccentSeed::Curated(curated) => ACCENTS
                .iter()
                .position(|(accent, _, _)| *accent == curated)
                .unwrap_or(0),
            AccentSeed::Custom { .. } => ACCENTS.len(),
        }
    }

    /// The field after the thickness choice, from `left`.
    pub(in crate::ui) fn draw_thickness_field(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        left: f32,
        row: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let field = LogicalRect {
            left,
            top: row.top,
            right: left + THICKNESS_FIELD_WIDTH,
            bottom: row.top + FIELD_HEIGHT,
        };
        let current = custom_thickness(&self.model)
            .map(|value| value.to_string())
            .unwrap_or_default();
        let editing = self
            .field
            .as_ref()
            .filter(|edit| edit.row == Some(RowId::Thickness))
            .map(|edit| &edit.edit);
        let look = FieldLook {
            text: &current,
            placeholder: "",
            editing,
            refused: self
                .note
                .as_ref()
                .is_some_and(|(row, _)| *row == RowId::Thickness),
            disabled,
            lead: 0.0,
            scroll: self.text_pointer.scroll(),
        };
        let caret = draw_text_field(context, palette, self.style, field, &look)?;
        if editing.is_some() {
            self.caret = caret;
        }
        let unit = LogicalRect {
            left: field.right + 6.0,
            right: row.right,
            ..field
        };
        context.draw_text(
            self.catalog.text(copy::UNIT_DIP),
            TextStyle::Caption,
            unit,
            palette.text_tertiary,
            TextAlignment::Leading,
        )?;
        self.field_hit(context, palette, field, RowId::Thickness, disabled)
    }

    /// The six accents and Custom.
    pub(in crate::ui) fn draw_accent_swatches(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let catalog = self.catalog;
        let mut swatches: Vec<Swatch<'_>> = ACCENTS
            .iter()
            .map(|(accent, preset, name)| Swatch {
                name: catalog.text(*name),
                fill: SwatchFill::Colour(self.model.colours.drawn_accent(*accent).unwrap_or_else(|| preset.swatch())),
            })
            .collect();
        swatches.push(Swatch {
            name: catalog.text(copy::CUSTOM_SWATCH),
            fill: SwatchFill::Custom,
        });
        let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
        let cells = accent_cells(&measure, catalog);
        let cells = swatch_cells((bounds.left, bounds.top), &cells, bounds.width());
        let hovered = match self.hover {
            Some(Target::Swatch(index)) => Some(index),
            _ => None,
        };
        let chosen = Some(self.chosen_swatch());
        draw_swatches(
            context, palette, &cells, &swatches, chosen, hovered, disabled,
        )?;
        for (index, cell) in cells.into_iter().enumerate() {
            let target = Target::Swatch(index);
            if self.shows_focus(target) {
                crate::ui::controls::draw_focus_ring(context, palette, self.style, cell, 6.0)?;
            }
            if !disabled {
                self.hits.push((cell, target));
            }
        }
        Ok(())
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
