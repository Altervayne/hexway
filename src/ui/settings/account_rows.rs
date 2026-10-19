//! Settings > Start's mirror of the person in Start's footer, so search finds
//! it: the name shown, a field that never holds the Windows name (empty, with
//! its placeholder, means the Windows name), and the picture shown, the
//! avatar as the footer draws it beside Change, which opens the picker in
//! Start. Each row's reset is its "Use my Windows" action; no page reset
//! takes them. Their steps in the history never carry a name.

// -- Crate Imports --
use super::SettingsView;
use super::control_size::ControlSize;
use super::copy;
use super::layout::RowLayout;
use super::outcome::{SettingsAction, SettingsOutcome};
use super::row_controls::RowButton;
use super::rows::{RowId, RowSpec};
use super::target::Target;
use crate::config::{BarStyle, Edit, SettingKey, Shown, normalize_alias};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextStyle};
use crate::ui::controls::{BUTTON_HEIGHT, ButtonKind, FIELD_HEIGHT, FieldLook, draw_text_field};
use crate::ui::copy::Phrase;
use crate::ui::widgets::{AVATAR_SIDE, avatar_box, avatar_request, draw_avatar};

/// The name field's width, and the gap between the avatar and Change.
const NAME_FIELD_WIDTH: f32 = 280.0;
const AVATAR_GAP: f32 = 8.0;

/// The room the account rows' controls take, or `None` for another row.
pub(in crate::ui) fn account_control_size(
    spec: RowSpec,
    measure: &dyn Fn(&str, TextStyle) -> f32,
    catalog: &Catalog,
) -> Option<ControlSize> {
    let (width, height) = match spec.id {
        RowId::AccountName => (NAME_FIELD_WIDTH, FIELD_HEIGHT),
        RowId::AccountPicture => {
            let button = (measure(catalog.text(copy::ACCOUNT_PICTURE_BUTTON), TextStyle::Caption) + 24.0).ceil();
            (AVATAR_SIDE + AVATAR_GAP + button, BUTTON_HEIGHT)
        }
        _ => return None,
    };
    // Under the row's text, so its words keep the row's whole width.
    Some(ControlSize {
        width,
        height,
        forced_wide: true,
    })
}

impl SettingsView {
    /// The alias the name field shows and starts from: empty for the
    /// Windows name.
    pub(in crate::ui) fn alias_text(&self) -> String {
        match &self.model.settings.account.name {
            Shown::Own(alias) => alias.clone(),
            Shown::Windows | Shown::Withheld => String::new(),
        }
    }

    /// Keep the name field's text, through the one normalization, when it
    /// changed; empty takes the alias out.
    pub(in crate::ui) fn apply_account_name(&mut self, text: &str) -> Option<SettingsOutcome> {
        let alias = normalize_alias(text);
        if alias == self.alias_text() {
            return None;
        }
        let label = Phrase::new(copy::ACCOUNT_NAME_CHANGED);
        Some(self.commit_edits((vec![Edit::AccountAlias(alias)], label), Some(RowId::AccountName)))
    }

    /// The picture row's reset: the picture and its crop go, as one step.
    pub(in crate::ui) fn account_picture_reset(&self) -> SettingsAction {
        let step = copy::ACCOUNT_PICTURE.step.unwrap_or(copy::ACCOUNT_NAME_CHANGED);
        SettingsAction::ResetKeys {
            label: Phrase::new(copy::STEP_RESET_SETTING).with_copy("setting", step),
            keys: vec![SettingKey::AccountPicture, SettingKey::AccountPictureFocus, SettingKey::AccountPictureZoom],
        }
    }

    /// Draw the account rows' controls; returns whether `row` is one.
    pub(in crate::ui) fn draw_account_control(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        row: &RowLayout,
        bounds: LogicalRect,
    ) -> Result<bool, RenderError> {
        let (id, disabled) = (row.spec.id, row.text.disabled());
        match id {
            RowId::AccountName => {
                let editing = self.field.as_ref().filter(|field| field.row == Some(id)).map(|field| &field.edit);
                let text = self.alias_text();
                let look = FieldLook {
                    text: &text,
                    placeholder: self.catalog.text(copy::ACCOUNT_NAME_PLACEHOLDER),
                    editing,
                    refused: false,
                    disabled,
                    lead: 0.0,
                    scroll: self.text_pointer.scroll(),
                };
                let caret = draw_text_field(context, palette, self.style, bounds, &look)?;
                if editing.is_some() {
                    self.caret = caret;
                }
                self.field_hit(context, palette, bounds, id, disabled)?;
            }
            RowId::AccountPicture => {
                let middle = (bounds.top + bounds.bottom) / 2.0;
                let picture = self.model.account.picture.clone();
                let finish = match self.style {
                    BarStyle::Premium => GlyphFinish::Round,
                    BarStyle::Console => GlyphFinish::Square,
                };
                if let Some(request) = avatar_request(&picture, self.style, context.dpi_scale()) {
                    let wanted = &mut self.colours.start_button.wanted;
                    wanted.retain(|held| held.key != request.key);
                    wanted.push(request);
                }
                draw_avatar(context, palette, (self.style, finish), &picture, avatar_box(self.style, bounds.left, middle))?;
                let button = LogicalRect {
                    left: bounds.left + AVATAR_SIDE + AVATAR_GAP,
                    ..bounds
                };
                let label = self.catalog.text(copy::ACCOUNT_PICTURE_BUTTON);
                let target = Target::Button(id);
                let kind = ButtonKind::Plain;
                self.draw_row_button(context, palette, button, RowButton { label, target, kind, disabled })?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::{ALIAS_CAP, BarStyle};
    use crate::locale::Catalog;
    use crate::ui::settings::SettingsView;
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::test_model::model;
    use crate::ui::start::StartKeyEvent;
    use std::time::Instant;

    #[test]
    fn the_name_field_stops_at_the_alias_length() {
        let mut view = SettingsView::new(model(), BarStyle::Premium, Catalog::english());
        view.begin_field(Some(RowId::AccountName));
        for _ in 0..ALIAS_CAP + 6 {
            view.on_key(StartKeyEvent::Character('a'), Instant::now());
        }
        let typed = view.field.as_ref().map(|field| field.edit.text().chars().count());
        assert_eq!(typed, Some(ALIAS_CAP));
    }
}
