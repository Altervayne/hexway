//! The Start button's page, reached from Appearance and leading back to it:
//! how the button looks on four kinds of bar, what it shows, one of Hexway's
//! glyphs, letters or a picture for it, where a picture filling it centres
//! and how far it zooms, and the corridor line under it. The position row
//! shows only while the button has a picture. Every choice is one step; a
//! drag on the crop stage shows as it goes and writes once when it ends.

// Submodules.
mod crop_stage;
mod crops_draw;
mod glyph_grid;
#[cfg(test)]
mod start_button_tests;

// -- Crate Imports --
use super::super::SettingsView;
use super::super::control_size::ControlSize;
use super::super::copy;
use super::super::model::SettingsModel;
use super::super::outcome::SettingsOutcome;
use super::super::pages::Page;
use super::super::rows::{Control, ON_OFF, RowId, RowSpec, row};
use super::super::target::Target;
use crate::config::{Edit, SettingKey, StartButtonMode, TileIcon};
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::copy::Phrase;
use crate::ui::start::{CropDrag, IconRequest};

pub(in crate::ui) use crop_stage::CROP_HEIGHT;

/// The rows of the Start button's page.
pub(in crate::ui) const START_BUTTON_PAGE: &[RowSpec] = &[
    row(
        RowId::StartButtonBack,
        copy::COLOURS_BACK,
        None,
        Control::Button(copy::COLOURS_BACK_BUTTON),
    ),
    row(RowId::StartButtonCrops, copy::START_BUTTON_CROPS, None, Control::Theme),
    row(
        RowId::StartButton,
        copy::START_BUTTON,
        Some(SettingKey::StartButton),
        Control::Segmented(copy::START_BUTTON_CHOICES),
    ),
    row(
        RowId::StartButtonGlyphs,
        copy::START_BUTTON_GLYPHS,
        Some(SettingKey::StartButtonIcon),
        Control::Theme,
    ),
    row(
        RowId::StartButtonLetters,
        copy::START_BUTTON_LETTERS,
        Some(SettingKey::StartButtonIcon),
        Control::Theme,
    ),
    row(
        RowId::StartButtonPicture,
        copy::START_BUTTON_PICTURE,
        Some(SettingKey::StartButtonIcon),
        Control::Button(copy::START_BUTTON_PICTURE_BUTTON),
    ),
    row(
        RowId::StartButtonCrop,
        copy::START_BUTTON_CROP,
        Some(SettingKey::StartButtonFocus),
        Control::Theme,
    ),
    row(
        RowId::StartButtonUnderline,
        copy::START_BUTTON_UNDERLINE,
        Some(SettingKey::StartButtonUnderline),
        ON_OFF,
    ),
];

/// What the page keeps between frames: a drag on the crop stage and the
/// position it shows, where the picture and the zoom track were drawn, and
/// the pictures the last frame drew, for the application to provide.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct StartButtonState {
    pub(in crate::ui) drag: Option<CropDrag>,
    pub(in crate::ui) draft: Option<((u16, u16), u16)>,
    pub(in crate::ui) stage_fit: Option<LogicalRect>,
    pub(in crate::ui) zoom_track: Option<LogicalRect>,
    pub(in crate::ui) wanted: Vec<IconRequest>,
}

/// The page's rows as the model has them: the position row only while the
/// button has a picture.
pub(in crate::ui) fn shown_rows(model: &SettingsModel, specs: &mut Vec<RowSpec>) {
    let pictured = matches!(model.settings.look.start_button.icon, Some(TileIcon::Image(_)));
    if !pictured {
        specs.retain(|spec| spec.id != RowId::StartButtonCrop);
    }
}

/// The room a Start button control takes, or `None` for a row that is not
/// one.
pub(in crate::ui) fn start_button_control_size(spec: RowSpec, room: f32) -> Option<ControlSize> {
    let wide = |height: f32| ControlSize {
        width: room,
        height,
        forced_wide: true,
    };
    Some(match spec.id {
        RowId::StartButtonCrops => wide(crops_draw::CROPS_HEIGHT),
        RowId::StartButtonGlyphs => wide(glyph_grid::grid_height(room)),
        RowId::StartButtonLetters => ControlSize {
            width: crate::ui::controls::FIELD_HEIGHT * 3.0,
            height: crate::ui::controls::FIELD_HEIGHT,
            forced_wide: false,
        },
        RowId::StartButtonCrop => wide(CROP_HEIGHT),
        _ => return None,
    })
}

impl SettingsView {
    /// Draw `id`'s control when it is one of the Start button's; returns
    /// whether it was.
    pub(in crate::ui) fn draw_start_button_control(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        (id, bounds): (RowId, LogicalRect),
        disabled: bool,
    ) -> Result<bool, RenderError> {
        match id {
            RowId::StartButtonCrops => self.draw_crops(context, palette, bounds)?,
            RowId::StartButtonGlyphs => self.draw_glyph_grid(context, palette, bounds, disabled)?,
            RowId::StartButtonLetters => self.draw_letters_field(context, palette, bounds, disabled)?,
            RowId::StartButtonCrop => self.draw_crop_stage(context, palette, bounds, disabled)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The pictures the last frame of the page drew, at the window's scale.
    pub fn wanted_pictures(&self) -> Vec<IconRequest> {
        self.colours.start_button.wanted.clone()
    }

    /// What activating a Start button target does; `None` for one that is
    /// not.
    pub(in crate::ui) fn start_button_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        Some(match target {
            Target::Button(RowId::StartButtonPage) => {
                self.go_to(Page::StartButton);
                SettingsOutcome::redraw(true)
            }
            Target::Button(RowId::StartButtonBack) => {
                self.go_to(Page::Appearance);
                SettingsOutcome::redraw(true)
            }
            Target::Line(RowId::StartButtonGlyphs, index) => {
                let (token, _) = crate::ui::glyphs::glyph_tokens::GLYPH_TOKENS.get(index)?;
                self.commit_icon(TileIcon::Glyph((*token).to_owned()))
            }
            Target::Line(RowId::StartButtonCrop, 0) => self.commit_position((50, 50), 100),
            Target::Line(RowId::StartButtonCrop, _) => SettingsOutcome::unchanged(),
            _ => return None,
        })
    }

    /// Show `icon` on the button, as one step: the mark gives way to an
    /// icon, and a fill keeps filling only with a picture.
    pub(in crate::ui) fn commit_icon(&mut self, icon: TileIcon) -> SettingsOutcome {
        let look = &self.model.settings.look.start_button;
        let picture = matches!(icon, TileIcon::Image(_));
        let mode = match look.mode {
            StartButtonMode::Fill if picture => None,
            StartButtonMode::Icon => None,
            _ => Some(StartButtonMode::Icon),
        };
        let mut edits = vec![Edit::StartButtonIcon(icon)];
        edits.extend(mode.map(Edit::StartButton));
        let label = Phrase::new(copy::STEP_START_BUTTON_PICTURE);
        self.commit_edits((edits, label), Some(RowId::StartButton))
    }

    /// Where a filling picture centres and how far it zooms, as one step.
    pub(in crate::ui) fn commit_position(&mut self, focus: (u16, u16), zoom: u16) -> SettingsOutcome {
        let look = &self.model.settings.look.start_button;
        if look.focus == focus && look.zoom == zoom {
            return SettingsOutcome::redraw(true);
        }
        let edits = vec![Edit::StartButtonFocus(focus), Edit::StartButtonZoom(zoom)];
        let label = Phrase::new(copy::STEP_START_BUTTON_POSITION);
        self.commit_edits((edits, label), Some(RowId::StartButtonCrop))
    }
}
