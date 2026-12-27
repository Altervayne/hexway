//! Drawing a Hexsnap editor: the canvas and the chrome on its surface, then
//! the caption's places handed to the hit test once the caption may answer.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::EditorInstance;
use super::caption::caption_map;
use crate::config::Module;
use crate::error::Error;
use crate::platform::{CaptionHitMap, WindowHandle, double_click_time};
use crate::render::{DpiScale, LogicalSize, RenderDevice};
use crate::ui::{BaseStill, EditorLook, EditorScene, draw_snap_editor};

impl EditorInstance {
    /// Draw the canvas and the chrome, then hand the caption's places to the
    /// hit test: none while a second click of the confirming one could still
    /// come, so it lands on the client and is held back.
    fn draw(&mut self, render_device: &RenderDevice, look: EditorLook<'_>) -> Result<(), Error> {
        let (dpi, size) = self.surface.scale_and_size();
        let scale = DpiScale::from_dots_per_inch(dpi);
        let across = LogicalSize { width: scale.physical_to_logical(size.width as i32), height: scale.physical_to_logical(size.height as i32) };
        self.view.set_window(self.handle.is_foreground(), self.handle.is_maximized());
        // A video's frame is smaller than its picture: the view scales it over the picture's size.
        let (still, scale) = (if self.video.is_some() { self.document.size() } else { (self.base.width(), self.base.height()) }, self.view.capture_scale());
        let base = BaseStill { key: Self::key_of(self.serial), size: still, bgra: self.base.bytes(), scale };
        let scene = EditorScene { document: &self.document, base };
        let view = &mut self.view;
        self.surface.draw(render_device, look.palette.surface_base, |context| draw_snap_editor(context, look, view, across, &scene))?;
        if let (Some(video), Some(wanted)) = (self.video.as_mut(), self.view.picture_pixels()) {
            video.follow_size(wanted);
        }
        self.follow_caption();
        Ok(())
    }

    /// Hand the hit test the caption map once the caption may answer.
    pub(super) fn follow_caption(&mut self) {
        self.caption_ready = self.arrival.caption_ready(Instant::now(), double_click_time());
        let (dpi, size) = self.surface.scale_and_size();
        let map = match self.caption_ready {
            true => caption_map(size.width, dpi, &self.view.caption_controls()),
            false => CaptionHitMap::default(),
        };
        self.handle.set_caption_hit_map(map);
    }
}

impl AppState {
    /// Draw the editor `window` is: whether it is one.
    pub(in crate::app::state) fn redraw_snap_editor(&mut self, window: WindowHandle) -> bool {
        let held = self.snap_editors.holds(window);
        if held {
            self.draw_snap_editor(window);
        }
        held
    }

    pub(super) fn draw_snap_editor(&mut self, window: WindowHandle) {
        if self.render_device_lost {
            return;
        }
        let look = EditorLook {
            palette: &self.settings.palette,
            instrument: &self.settings.instrument_palette,
            style: self.settings.effective.look.start_style,
            catalog: self.catalog(),
        };
        let offers_pick = self.snap_editors.installed.has(Module::Hexpick);
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        editor.view.offer_pick(offers_pick);
        let drawn = editor.draw(&self.render_device, look);
        if let Err(error) = drawn {
            self.note_render_failure("Hexsnap editor draw failed", &error);
        }
    }

    /// Draw every editor, as after a new render device.
    pub(in crate::app::state) fn draw_snap_editors(&mut self) {
        let windows: Vec<WindowHandle> = self.snap_editors.open.iter().map(|editor| editor.handle).collect();
        windows.into_iter().for_each(|window| self.draw_snap_editor(window));
    }
}
