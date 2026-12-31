//! The settings window's frame, or the editor window's, and what moves in
//! it. Hover and press are painted in the base, under the text, so the
//! window keeps ClearType; the compositor carries only the caret of the
//! field being typed in, which blinks with the system blink and holds still
//! 5 s after the last key.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::SettingsView;
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LayerKey, LayerMotion, LayerPainter, LayerScene, LayerSpec, MotionScale,
    RenderContext,
};

const CARET_KEY: LayerKey = LayerKey(1);
/// The caret holds still this long after the last key.
const CARET_STEADY_AFTER: Duration = Duration::from_secs(5);

/// Draws the settings window: its base and its caret.
pub struct SettingsPainter<'a> {
    pub view: &'a mut SettingsView,
    pub palette: &'a Palette,
}

impl LayerPainter for SettingsPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let view = &mut *self.view;
        let palette = self.palette;
        view.hits.clear();
        let scroll = view.caret.as_ref().map_or(0.0, |shown| shown.layout.shift());
        view.text_pointer.keep_scroll(scroll);
        view.caret = None;
        if view.is_colour_history() {
            return view.draw_colour_history(context, palette);
        }
        if view.is_converter() {
            return view.draw_converter(context, palette);
        }
        if view.is_modules_history() {
            return view.draw_modules_history(context, palette);
        }
        if view.is_update_window() {
            return view.draw_update_window(context, palette);
        }
        let regions = view.regions();
        view.draw_title_bar(context, palette, regions.title)?;
        if view.record_open().is_some() {
            view.draw_record_header(context, palette)?;
            view.draw_content(context, palette)?;
            view.draw_record_foot(context, palette, regions.status)?;
        } else {
            view.draw_rail(context, palette, regions.rail)?;
            view.draw_header(context, palette)?;
            view.draw_content_landing(context, palette)?;
            view.draw_status(context, palette, regions.status)?;
            view.draw_ring_sheet(context, palette)?;
            view.draw_ring_carried(context, palette)?;
        }
        view.draw_text_menu(context, palette)
    }

    fn scene(&mut self) -> LayerScene {
        let view = &*self.view;
        let mut layers = Vec::new();
        // The field's menu is drawn in the base, so the caret waits under it.
        if let Some(rect) = view.caret().filter(|_| view.text_menu.is_none()) {
            let opacity = match view.style {
                BarStyle::Premium => 1.0,
                BarStyle::Console => 0.8,
            };
            let motion = match view.caret_blink {
                Some(half_period) if view.motion_scale != MotionScale::Off => LayerMotion::Blink {
                    half_period,
                    steady_after: CARET_STEADY_AFTER,
                    generation: view.caret_generation,
                },
                _ => LayerMotion::None,
            };
            layers.push(
                LayerSpec::solid(CARET_KEY, self.palette.accent, rect, 0.0)
                    .with_opacity(opacity)
                    .with_motion(motion),
            );
        }
        LayerScene { layers }
    }

    fn paint_layer(
        &mut self,
        _key: LayerKey,
        _context: &mut RenderContext<'_>,
    ) -> Result<(), RenderError> {
        Ok(())
    }
}
