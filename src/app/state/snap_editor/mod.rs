//! The Hexsnap editor's windows: one per capture handed to it, each an
//! ordinary window on the settings window's frame, with its own surface on
//! the shared device. A window holds its background and the Close cell at
//! the right end of its caption band. The band drags it and the cell closes
//! it, as Esc, Alt+F4, its button's menu on Hexway's bar and a close from
//! outside do: each closes that window and only it, through the one close
//! request, and quitting closes them all first. Each has its own button on
//! Hexway's bar, which asks for attention while Windows keeps the
//! foreground from it. Field order is drop order, so the surface releases
//! before the window is destroyed.

// Submodules.
mod arrival;
mod input;
mod open;

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::settings_instance::fallback_size;
use crate::app::own_window_icon::OwnWindowIcon;
use crate::error::Error;
use crate::platform::{
    CaptionButton, CaptionHitMap, PhysicalPoint, PhysicalSize, ScreenRectangle, Window, WindowHandle,
    create_settings_window, double_click_time,
};
use crate::render::theme::Palette;
use crate::render::{DpiScale, LogicalSize, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::screen_tools::VirtualPoint;
use crate::ui::{EDITOR_CAPTION_HEIGHT, EditorCaption, draw_snap_editor, editor_close_cell};
use arrival::Arrival;

/// The client size an editor opens at, and the smallest it can be made.
const OPEN_SIZE: LogicalSize = LogicalSize { width: 720.0, height: 560.0 };
/// How far down from the top a restored window resizes.
const RESIZE_BAND: f32 = 4.0;

/// The editors open, oldest first, and the serial the next one takes.
#[derive(Default)]
pub(super) struct SnapEditors {
    pub(super) open: Vec<EditorInstance>,
    next_serial: u32,
}

/// One editor window and what backs it.
pub(super) struct EditorInstance {
    handle: WindowHandle,
    surface: WindowSurface,
    /// Its own, for its button on Hexway's bar.
    serial: u32,
    /// Windows kept the foreground from it, and it has not been in front
    /// since: its button asks for attention.
    refused: bool,
    /// The Close cell under the pointer, and a press on it not up yet.
    close: EditorCaption,
    /// The confirming input's tail, and whether the caption answers yet.
    arrival: Arrival,
    caption_ready: bool,
    _window: Window,
    /// After the window: an icon outlives the window showing it.
    icon: OwnWindowIcon,
}

/// Where the caption's parts sit in a client `width` pixels across at
/// `dpi`: the band that drags, the top band that resizes, the Close cell.
fn caption_map(width: u32, dpi: u32) -> CaptionHitMap {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let cell = editor_close_cell(scale.physical_to_logical(width as i32));
    let close = ScreenRectangle {
        left: scale.logical_to_physical(cell.left),
        top: 0,
        right: width as i32,
        bottom: scale.logical_to_physical(cell.bottom),
    };
    CaptionHitMap {
        caption_bottom: scale.logical_to_physical(EDITOR_CAPTION_HEIGHT),
        resize_band: scale.logical_to_physical(RESIZE_BAND),
        buttons: vec![(CaptionButton::Close, close)],
        controls: Vec::new(),
    }
}

/// Whether `position` is on the Close cell of `map`.
fn on_close(map: &CaptionHitMap, position: PhysicalPoint) -> bool {
    map.buttons.iter().any(|(button, cell)| {
        *button == CaptionButton::Close
            && (cell.left..cell.right).contains(&position.x)
            && (cell.top..cell.bottom).contains(&position.y)
    })
}

/// Whether an editor's button still asks for attention: refused the
/// foreground, and not in front since.
fn still_refused(refused: bool, in_front: bool) -> bool {
    refused && !in_front
}

impl EditorInstance {
    /// Create the window, hidden, its client at `client` on a screen of
    /// `dpi`, named `title`, its surface at the client's size as the window
    /// reports it; `pointer` is where the confirming input left the pointer.
    fn new(
        render_device: &RenderDevice,
        (client, dpi): (ScreenRectangle, u32),
        (title, serial): (&str, u32),
        pointer: Option<VirtualPoint>,
    ) -> Result<EditorInstance, Error> {
        let window = create_settings_window(client, dpi, title)?;
        let handle = window.handle();
        handle.set_minimum_size(OPEN_SIZE.width as u32, OPEN_SIZE.height as u32);
        let dpi = handle.dpi();
        let size = fallback_size(handle.client_size(), client);
        let surface = render_device.create_window_surface(handle, size, dpi, SurfaceOpacity::Opaque)?;
        let mut icon = OwnWindowIcon::default();
        icon.follow(handle, dpi, render_device);
        let (close, arrival) = (EditorCaption::default(), Arrival::new(pointer, Instant::now()));
        Ok(EditorInstance { handle, surface, serial, refused: false, close, arrival, caption_ready: false, _window: window, icon })
    }

    /// Draw the background and the Close cell, then hand the caption's
    /// places to the hit test: none while a second click of the confirming
    /// one could still come, so it lands on the client and is held back.
    fn draw(&mut self, render_device: &RenderDevice, palette: &Palette) -> Result<(), Error> {
        let (dpi, size) = self.surface.scale_and_size();
        let width = DpiScale::from_dots_per_inch(dpi).physical_to_logical(size.width as i32);
        let caption = EditorCaption { active: self.handle.is_foreground(), ..self.close };
        self.surface.draw(render_device, palette.surface_base, |context| draw_snap_editor(context, palette, width, caption))?;
        self.follow_caption();
        Ok(())
    }

    /// Hand the hit test the caption map once the caption may answer.
    fn follow_caption(&mut self) {
        self.caption_ready = self.arrival.caption_ready(Instant::now(), double_click_time());
        let (dpi, size) = self.surface.scale_and_size();
        let map = if self.caption_ready { caption_map(size.width, dpi) } else { CaptionHitMap::default() };
        self.handle.set_caption_hit_map(map);
    }

    /// Take a new client size and scale; a minimized window keeps its own.
    fn resize(&mut self, size: PhysicalSize, dpi: u32, render_device: &RenderDevice) -> Result<(), Error> {
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        self.surface.resize(size, dpi)?;
        self.icon.follow(self.handle, dpi, render_device);
        Ok(())
    }
}

impl SnapEditors {
    /// Whether `window` is an editor's.
    pub(super) fn holds(&self, window: WindowHandle) -> bool {
        self.open.iter().any(|editor| editor.handle == window)
    }

    fn find_mut(&mut self, window: WindowHandle) -> Option<&mut EditorInstance> {
        self.open.iter_mut().find(|editor| editor.handle == window)
    }

    /// Each open editor's serial, window and whether its button asks for
    /// attention.
    pub(super) fn buttons(&self) -> impl Iterator<Item = (u32, WindowHandle, bool)> + '_ {
        self.open.iter().map(|editor| (editor.serial, editor.handle, editor.refused))
    }

    /// The window of the editor with `serial`, while it is open.
    pub(super) fn handle_of(&self, serial: u32) -> Option<WindowHandle> {
        self.open.iter().find(|editor| editor.serial == serial).map(|editor| editor.handle)
    }

    /// Move every editor's surface onto `render_device`.
    pub(super) fn rebind(&mut self, render_device: &RenderDevice) -> Result<(), crate::render::Error> {
        self.open.iter_mut().try_for_each(|editor| editor.surface.rebind(render_device))
    }

    /// The serial a new editor takes.
    fn take_serial(&mut self) -> u32 {
        let serial = self.next_serial;
        self.next_serial = serial.wrapping_add(1);
        serial
    }
}

impl AppState {
    /// Draw the editor `window` is: whether it is one.
    pub(super) fn redraw_snap_editor(&mut self, window: WindowHandle) -> bool {
        let held = self.snap_editors.holds(window);
        if held {
            self.draw_snap_editor(window);
        }
        held
    }

    fn draw_snap_editor(&mut self, window: WindowHandle) {
        if self.render_device_lost {
            return;
        }
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        let drawn = editor.draw(&self.render_device, &self.settings.palette);
        if let Err(error) = drawn {
            self.note_render_failure("Hexsnap editor draw failed", &error);
        }
    }

    /// Draw every editor, as after a new render device.
    pub(super) fn draw_snap_editors(&mut self) {
        let windows: Vec<WindowHandle> = self.snap_editors.open.iter().map(|editor| editor.handle).collect();
        windows.into_iter().for_each(|window| self.draw_snap_editor(window));
    }

    /// The foreground moved among Hexway's windows: an editor in front no
    /// longer asks for attention, and each draws its Close cell as active
    /// or not.
    pub(super) fn follow_snap_editors_front(&mut self) {
        for editor in &mut self.snap_editors.open {
            editor.refused = still_refused(editor.refused, editor.handle.is_foreground());
            editor.handle.invalidate_all();
        }
    }

    /// The editor `window` took a new client size or scale: it draws at it.
    pub(super) fn on_snap_editor_resize(&mut self, window: WindowHandle, size: PhysicalSize, dpi: u32) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        if let Err(error) = editor.resize(size, dpi, &self.render_device) {
            self.note_render_failure("Hexsnap editor resize failed", &error);
        }
        self.draw_snap_editor(window);
    }

    /// Follow the size and scale the editor `window` reports now, then draw:
    /// a show from inside a handler loses its own size message.
    fn sync_snap_editor(&mut self, window: WindowHandle) {
        if window.is_minimized() {
            return;
        }
        self.on_snap_editor_resize(window, window.client_size(), window.dpi());
    }

    /// Close the editor `window` is, and only it; its button goes.
    pub(super) fn close_snap_editor(&mut self, window: WindowHandle) {
        self.snap_editors.open.retain(|editor| editor.handle != window);
        self.refresh_window_lists();
    }

    /// Close every editor, as quitting begins.
    pub(super) fn close_snap_editors(&mut self) {
        if !self.snap_editors.open.is_empty() {
            self.snap_editors.open.clear();
            self.refresh_window_lists();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{caption_map, on_close, still_refused};
    use crate::platform::{CaptionButton, PhysicalPoint, ScreenRectangle};

    #[test]
    fn the_caption_band_drags_its_top_edge_resizes_and_its_right_end_closes_at_every_scale() {
        let at_100 = caption_map(720, 96);
        assert_eq!((at_100.caption_bottom, at_100.resize_band), (40, 4));
        let close = ScreenRectangle { left: 674, top: 0, right: 720, bottom: 40 };
        assert_eq!(at_100.buttons, [(CaptionButton::Close, close)], "the only button");
        assert!(at_100.controls.is_empty());
        let at_150 = caption_map(1080, 144);
        assert_eq!((at_150.caption_bottom, at_150.resize_band), (60, 6));
        let close = ScreenRectangle { left: 1011, top: 0, right: 1080, bottom: 60 };
        assert_eq!(at_150.buttons, [(CaptionButton::Close, close)]);
    }

    #[test]
    fn only_a_point_on_the_close_cell_closes() {
        let map = caption_map(720, 96);
        let point = |x, y| PhysicalPoint { x, y };
        assert!(on_close(&map, point(674, 0)) && on_close(&map, point(719, 39)));
        assert!(!on_close(&map, point(673, 20)), "the band beside it drags");
        assert!(!on_close(&map, point(700, 40)), "the canvas under it");
        assert!(!on_close(&map, point(720, 20)), "past the client");
    }

    #[test]
    fn a_refused_editor_asks_for_attention_until_it_has_been_in_front() {
        assert!(still_refused(true, false), "Windows kept the foreground: its button flashes");
        assert!(!still_refused(true, true), "once in front it stops, for good");
        assert!(!still_refused(false, false), "never refused: never asks");
    }
}
