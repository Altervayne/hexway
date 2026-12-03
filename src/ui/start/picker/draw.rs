//! The picker, drawn in its own layer over the scrim: the header with Reset,
//! the tabs, the tab's body, and the footer with Done. Every control's place
//! is recorded as it is drawn, so the pointer hits what is on screen.

// -- Crate Imports --
use super::crop::{STAGE_HEIGHT, STAGE_WIDTH};
use super::{PickerHit, PickerTab};
use crate::config::{BarStyle, IconMode, TileIcon};
use crate::render::theme::Palette;
use crate::render::{
    DpiScale, Error as RenderError, Fill, LayerKey, LayerSpec, LogicalPoint, LogicalRect,
    RenderContext, Shadow, Shape, TextAlignment, TextStyle,
};
use crate::ui::copy::fit_value;
use crate::ui::start::Start;
use crate::ui::start::icons::IconRequest;
use crate::ui::start::start_menu_copy::{
    PICKER_DONE, PICKER_EVERYWHERE, PICKER_HELP, PICKER_HELP_SHORT, PICKER_HELP_SHORTEST,
    PICKER_RESET, PICKER_THIS_TILE, PICKER_TITLE,
};
use crate::ui::start::account::account_words::PICKER_TITLE as ACCOUNT_TITLE;
use crate::ui::start::target::Target;
use crate::ui::start::tile_face::{PictureFit, icon_fit, picture_request};

const PICKER_SCRIM_KEY: LayerKey = LayerKey(17);
pub(in crate::ui::start) const PICKER_KEY: LayerKey = LayerKey(18);
pub(super) const PANEL_WIDTH: f32 = 408.0;
const PANEL_TOP: f32 = 57.0;
pub(super) const PADDING: f32 = 16.0;
pub(super) const CELL: f32 = 40.0;
pub(super) const PITCH: f32 = 46.0;
/// The cells in a row of the glyph and recent grids.
pub(super) const COLUMNS: usize = 8;
pub(super) const PREVIEW: f32 = 48.0;
/// The room the title takes, its name trimmed first when long.
const TITLE_WIDTH: f32 = 280.0;
pub(super) fn rect(left: f32, top: f32, width: f32, height: f32) -> LogicalRect {
    LogicalRect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

pub(super) fn point(x: f32, y: f32) -> LogicalPoint {
    LogicalPoint { x, y }
}

impl Start {
    /// Where the picker's panel sits.
    fn picker_panel(&self) -> LogicalRect {
        let left = ((self.size.width - PANEL_WIDTH) / 2.0).round();
        rect(
            left,
            PANEL_TOP,
            PANEL_WIDTH,
            self.size.height - PANEL_TOP - 8.0,
        )
    }

    /// The scrim and the picker's layer, while it is open.
    pub(in crate::ui::start) fn picker_layers(
        &self,
        layers: &mut Vec<LayerSpec>,
        palette: &Palette,
    ) {
        if self.picker.open.is_none() {
            return;
        }
        layers.push(LayerSpec::solid(
            PICKER_SCRIM_KEY,
            palette.scrim,
            self.scrim_rect(),
            0.0,
        ));
        let panel = self.picker_panel();
        let layer = rect(
            panel.left - 24.0,
            panel.top - 8.0,
            panel.width() + 48.0,
            panel.height() + 16.0,
        );
        layers.push(LayerSpec::painted(PICKER_KEY, layer, true));
    }

    /// The pictures the picker shows at `scale`.
    pub(in crate::ui::start) fn picker_pictures(&self, scale: DpiScale) -> Vec<IconRequest> {
        let (Some(picker), Some(look)) = (&self.picker.open, self.picker_look()) else {
            return Vec::new();
        };
        match (picker.tab, &look.icon) {
            (PickerTab::Image, Some(TileIcon::Image(name))) => {
                let (fit, size) = match look.mode {
                    IconMode::Fill => (PictureFit::Contain, (STAGE_WIDTH, STAGE_HEIGHT)),
                    IconMode::Icon => (icon_fit(look.shape), (PREVIEW, PREVIEW)),
                };
                vec![picture_request(name, fit, size, scale)]
            }
            (PickerTab::Recent, _) => self
                .picker
                .recent
                .iter()
                .map(|name| picture_request(name, PictureFit::Contain, (CELL, CELL), scale))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Paint the picker and record its controls.
    pub(in crate::ui::start) fn draw_picker(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let (Some(tab), Some(look), Some(tile)) = (
            self.picker.open.as_ref().map(|picker| picker.tab),
            self.picker_look(),
            self.picker_tile(),
        ) else {
            return Ok(());
        };
        let panel = self.picker_panel();
        self.hits
            .push((self.scrim_rect(), Target::Picker(PickerHit::Scrim)));
        self.hits.push((panel, Target::Picker(PickerHit::Panel)));
        let plate = self.panel_plate(panel);
        context.draw_shadow(
            &[plate],
            Shadow {
                offset: crate::render::LogicalPoint { x: 0.0, y: 8.0 },
                blur: 24.0,
                color: palette.shadow_key,
            },
        )?;
        context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        context.outline_shape(&plate, palette.stroke_subtle)?;

        // The header and the tabs.
        let inner_left = panel.left + PADDING;
        let inner_right = panel.right - PADDING;
        let title = match self.picking_for_account() {
            // The account's title names no one.
            true => self.text(ACCOUNT_TITLE).to_owned(),
            false => fit_value(
                &tile.label,
                TITLE_WIDTH,
                |name| self.catalog.fill(PICKER_TITLE, [name]),
                |text| context.measure_text(text, TextStyle::BodyStrong).width,
            ),
        };
        context.draw_text(
            &title,
            TextStyle::BodyStrong,
            rect(inner_left, panel.top + 14.0, TITLE_WIDTH, 20.0),
            palette.text_primary,
            TextAlignment::Leading,
        )?;
        self.text_action(
            context,
            palette,
            self.text(PICKER_RESET),
            point(inner_right, panel.top + 14.0),
            PickerHit::Reset,
            false,
        )?;
        let segment_width = ((inner_right - inner_left) / 3.0).floor();
        for (index, each) in PickerTab::ALL.iter().enumerate() {
            let bounds = rect(
                inner_left + index as f32 * segment_width,
                panel.top + 52.0,
                segment_width,
                32.0,
            );
            self.segment(
                context,
                palette,
                bounds,
                self.text(each.label()),
                *each == tab,
                PickerHit::Tab(index),
            )?;
        }

        // The body.
        let body_top = panel.top + 96.0;
        match tab {
            PickerTab::Glyphs => {
                self.draw_glyphs_tab(context, palette, &look, inner_left, body_top)?
            }
            PickerTab::Image => {
                self.draw_image_tab(context, palette, &look, tile.size, inner_left, body_top)?
            }
            PickerTab::Recent => self.draw_recent_tab(context, palette, inner_left, body_top)?,
        }

        // The footer: Done, and the hint in the room left of it, shortened
        // rather than cut off when the full one does not fit.
        let footer_top = panel.bottom - 40.0;
        let done_left = self.text_action(
            context,
            palette,
            self.text(PICKER_DONE),
            point(inner_right, footer_top + 2.0),
            PickerHit::Done,
            true,
        )?;
        let room = done_left - 8.0 - inner_left;
        if self.scope_offered() {
            return self.draw_scope(context, palette, rect(inner_left, footer_top, room, 28.0));
        }
        let hint = [self.text(PICKER_HELP), self.text(PICKER_HELP_SHORT)]
            .into_iter()
            .find(|hint| context.measure_text(hint, TextStyle::Caption).width <= room)
            .unwrap_or(self.text(PICKER_HELP_SHORTEST));
        context.draw_text(
            hint,
            TextStyle::Caption,
            rect(inner_left, footer_top, room, 24.0),
            palette.text_tertiary,
            TextAlignment::Leading,
        )
    }

    /// Whom a pick is for, in the foot: this tile, or its app everywhere.
    fn draw_scope(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        room: LogicalRect,
    ) -> Result<(), RenderError> {
        let everywhere = self.picker.open.as_ref().is_some_and(|picker| picker.everywhere);
        let labels = [self.text(PICKER_THIS_TILE).to_owned(), self.text(PICKER_EVERYWHERE).to_owned()];
        let width = labels
            .iter()
            .map(|label| context.measure_text(label, TextStyle::Caption).width.ceil() + 24.0)
            .fold(0.0_f32, f32::max)
            .min((room.width() / 2.0).floor());
        for (index, label) in labels.iter().enumerate() {
            let on = (index == 1) == everywhere;
            let bounds = rect(room.left + index as f32 * width, room.top, width, room.height());
            self.segment(context, palette, bounds, label, on, PickerHit::Scope(index == 1))?;
        }
        Ok(())
    }

    fn panel_plate(&self, bounds: LogicalRect) -> Shape {
        match self.style {
            BarStyle::Premium => Shape::RoundedRect {
                bounds,
                radius: 12.0,
            },
            BarStyle::Console => Shape::Chamfer { bounds, cut: 12.0 },
        }
    }
}
