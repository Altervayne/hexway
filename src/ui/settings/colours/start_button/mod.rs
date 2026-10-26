//! The Start button's page, reached from Appearance and leading back to it:
//! the main bar's button in three still views; what it shows (the logo or
//! an icon of one's own), the accent line under the icon, and whether it
//! widens into a search field; then the icon itself, one of Hexway's glyphs,
//! letters or a picture, whether a picture fills the button, and where a
//! filling one centres and how far it zooms. The fill row shows only with a
//! picture, and the position row only while it fills. Every choice is one
//! step; a drag on the crop stage shows as it goes and writes once when it
//! ends.

// Submodules.
mod bar_preview;
mod crop_stage;
mod glyph_grid;
#[cfg(test)]
mod start_button_tests;

// -- Crate Imports --
use super::super::SettingsView;
use super::super::control_size::ControlSize;
use super::super::copy;
use super::super::model::SettingsModel;
use super::super::outcome::SettingsOutcome;
use super::super::rows::{Control, ON_OFF, RowId, RowSpec, row};
use super::super::target::Target;
use crate::config::{Edit, SettingKey, StartButtonLook, StartButtonMode, StartButtonSearch, TileIcon};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::copy::Phrase;
use crate::ui::start::{CropDrag, IconRequest};

pub(in crate::ui) use crop_stage::CROP_HEIGHT;

/// The rows of the Start button's page.
pub(in crate::ui) const START_BUTTON_PAGE: &[RowSpec] = &[
    row(RowId::StartButtonPreview, copy::START_BUTTON_PREVIEW, None, Control::Theme),
    row(
        RowId::StartButton,
        copy::START_BUTTON,
        Some(SettingKey::StartButton),
        Control::Segmented(copy::START_BUTTON_CHOICES),
    ),
    row(
        RowId::StartButtonUnderline,
        copy::START_BUTTON_UNDERLINE,
        Some(SettingKey::StartButtonUnderline),
        ON_OFF,
    ),
    row(
        RowId::StartButtonSearch,
        copy::START_SEARCH_FIELD,
        Some(SettingKey::StartButtonSearch),
        Control::Segmented(copy::START_SEARCH_FIELD_CHOICES),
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
    row(RowId::StartButtonFill, copy::START_BUTTON_FILL, Some(SettingKey::StartButton), ON_OFF),
    row(
        RowId::StartButtonCrop,
        copy::START_BUTTON_CROP,
        Some(SettingKey::StartButtonFocus),
        Control::Theme,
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

/// Whether the button has a picture, which the fill row needs.
pub(in crate::ui) fn pictured(look: &StartButtonLook) -> bool {
    matches!(look.icon, Some(TileIcon::Image(_)))
}

/// Whether the button's picture fills it, which the position row needs.
pub(in crate::ui) fn filling(look: &StartButtonLook) -> bool {
    pictured(look) && look.mode == StartButtonMode::Fill
}

/// The page's rows as the model has them: the fill row only with a
/// picture, and the position row only while it fills.
pub(in crate::ui) fn shown_rows(model: &SettingsModel, specs: &mut Vec<RowSpec>) {
    let look = &model.settings.look.start_button;
    specs.retain(|spec| match spec.id {
        RowId::StartButtonFill => pictured(look),
        RowId::StartButtonCrop => filling(look),
        _ => true,
    });
}

/// The look `icon` leaves the button in once it is written, as Enter or a
/// click writes it: the logo gives way to an icon, and a fill keeps filling
/// only with a picture.
pub(in crate::ui) fn look_with_icon(look: &StartButtonLook, icon: TileIcon) -> StartButtonLook {
    let mode = match look.mode {
        StartButtonMode::Fill if matches!(icon, TileIcon::Image(_)) => StartButtonMode::Fill,
        _ => StartButtonMode::Icon,
    };
    StartButtonLook {
        mode,
        icon: Some(icon),
        ..look.clone()
    }
}

/// The help a Start button row says in place of its own, when the model
/// calls for one: an icon chosen with none set, a picture set, or a field
/// wanted that the main bar has no room for now.
pub(in crate::ui) fn start_button_help(model: &SettingsModel, id: RowId, catalog: &Catalog) -> Option<String> {
    let look = &model.settings.look.start_button;
    let key = match id {
        RowId::StartButton if look.mode != StartButtonMode::Logo && look.icon.is_none() => copy::START_BUTTON_UNSET,
        RowId::StartButtonPicture if pictured(look) => copy::START_BUTTON_PICTURE_SET,
        RowId::StartButtonSearch
            if look.search == StartButtonSearch::WhenRoom
                && model.start_slice.is_some_and(|slice| slice.compact()) =>
        {
            copy::START_SEARCH_FIELD_NO_ROOM
        }
        _ => return None,
    };
    Some(catalog.text(key).to_owned())
}

/// The room a Start button control takes, or `None` for a row that is not
/// one.
pub(in crate::ui) fn start_button_control_size(model: &SettingsModel, spec: RowSpec, room: f32) -> Option<ControlSize> {
    let wide = |height: f32| ControlSize {
        width: room,
        height,
        forced_wide: true,
    };
    Some(match spec.id {
        RowId::StartButtonPreview => wide(bar_preview::preview_height(model, room)),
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
            RowId::StartButtonPreview => self.draw_bar_preview(context, palette, bounds)?,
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

    /// Ask for `request`'s picture once this frame, however often it draws.
    pub(in crate::ui) fn want_picture(&mut self, request: IconRequest) {
        let wanted = &mut self.colours.start_button.wanted;
        wanted.retain(|held| held.key != request.key);
        wanted.push(request);
    }

    /// The main bar's Start button as it last laid it out, for the preview.
    /// Returns whether it changed.
    pub fn set_start_slice(&mut self, slice: Option<crate::ui::StartSlice>) -> bool {
        let changed = self.model.start_slice != slice;
        self.model.start_slice = slice;
        changed
    }

    /// What activating a Start button target does; `None` for one that is
    /// not.
    pub(in crate::ui) fn start_button_activate(&mut self, target: Target) -> Option<SettingsOutcome> {
        Some(match target {
            Target::Line(RowId::StartButtonGlyphs, index) => {
                let (token, _) = crate::ui::glyphs::glyph_tokens::GLYPH_TOKENS.get(index)?;
                self.commit_icon(TileIcon::Glyph((*token).to_owned()))
            }
            Target::Line(RowId::StartButtonCrop, 0) => self.commit_position((50, 50), 100),
            Target::Line(RowId::StartButtonCrop, _) => SettingsOutcome::unchanged(),
            _ => return None,
        })
    }

    /// Show `icon` on the button, as one step, in the look `look_with_icon`
    /// gives.
    pub(in crate::ui) fn commit_icon(&mut self, icon: TileIcon) -> SettingsOutcome {
        let look = &self.model.settings.look.start_button;
        let mode = look_with_icon(look, icon.clone()).mode;
        let mut edits = vec![Edit::StartButtonIcon(icon)];
        edits.extend((mode != look.mode).then_some(Edit::StartButton(mode)));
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
