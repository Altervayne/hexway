//! The Hexsnap editor's windows: one per capture handed to it, each an
//! ordinary window on the settings window's frame, with its own surface on
//! the shared device. A window holds the editor's chrome (`EditorView`): its
//! title bar, tool rail, property strip and status bar, armed as the last
//! session left them. The band drags it and its buttons minimize, maximize
//! and close it, as Esc, Alt+F4, its button's menu on Hexway's bar and a
//! close from outside do: each closes that window and only it, through the
//! one close request, and quitting closes them all first. Each has its own
//! button on Hexway's bar, which asks for attention while Windows keeps the
//! foreground from it. Field order is drop order, so the surface releases
//! before the window is destroyed.

// Submodules.
mod arrival;
mod caption;
mod edit_worker;
mod flatten;
mod input;
mod keys;
mod open;
mod output;
mod tip;

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::settings_instance::fallback_size;
use crate::app::own_window_icon::OwnWindowIcon;
use crate::error::Error;
use crate::platform::{
    CaptionHitMap, ImagePixels, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_settings_window, double_click_time,
};
use crate::render::{DpiScale, LogicalSize, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::screen_tools::{Document, VirtualPoint};
use crate::ui::{BaseStill, EditorLook, EditorScene, EditorView, draw_snap_editor};
use arrival::Arrival;
use caption::caption_map;
pub(super) use open::EditorCapture;
use tip::EditorTipSide;

/// The editors open, oldest first, the serial the next one takes, and the
/// tip they share.
#[derive(Default)]
pub(super) struct SnapEditors {
    pub(super) open: Vec<EditorInstance>,
    next_serial: u32,
    tip: EditorTipSide,
    /// Copy, Save as and Done under way, and the worker writing them.
    outputs: output::EditorOutputs,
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
    /// The chrome: what is armed, what the pointer is over, where the last
    /// frame put each part.
    view: EditorView,
    /// The marks over the still, and the still: the device holds a copy
    /// under `key_of(serial)`, uploaded again after a new device.
    document: Document,
    base: ImagePixels,
    /// The confirming input's tail, and whether the caption answers yet.
    arrival: Arrival,
    caption_ready: bool,
    _window: Window,
    /// After the window: an icon outlives the window showing it.
    icon: OwnWindowIcon,
}

/// Whether an editor's button still asks for attention: refused the
/// foreground, and not in front since.
fn still_refused(refused: bool, in_front: bool) -> bool {
    refused && !in_front
}

impl EditorInstance {
    /// Create the window, hidden, its client at `client` on a screen of
    /// `dpi`, named `title`, its surface at the client's size as the window
    /// reports it; `pointer` is where the confirming input left the pointer,
    /// and `view` the chrome it opens with.
    fn new(
        render_device: &RenderDevice,
        (client, dpi): (ScreenRectangle, u32),
        (title, serial): (&str, u32),
        (pointer, view, minimum): (Option<VirtualPoint>, EditorView, LogicalSize),
        (document, base): (Document, ImagePixels),
    ) -> Result<EditorInstance, Error> {
        let window = create_settings_window(client, dpi, title)?;
        let handle = window.handle();
        handle.set_minimum_size(minimum.width as u32, minimum.height as u32);
        let dpi = handle.dpi();
        let size = fallback_size(handle.client_size(), client);
        let surface = render_device.create_window_surface(handle, size, dpi, SurfaceOpacity::Opaque)?;
        let mut icon = OwnWindowIcon::default();
        icon.follow(handle, dpi, render_device);
        let arrival = Arrival::new(pointer, Instant::now());
        Ok(EditorInstance {
            handle,
            surface,
            serial,
            refused: false,
            view,
            document,
            base,
            arrival,
            caption_ready: false,
            _window: window,
            icon,
        })
    }

    /// The key the device holds editor `serial`'s still under.
    fn key_of(serial: u32) -> u64 {
        u64::from(serial)
    }

    /// Draw the canvas and the chrome, then hand the caption's places to the
    /// hit test: none while a second click of the confirming one could still
    /// come, so it lands on the client and is held back.
    fn draw(&mut self, render_device: &RenderDevice, look: EditorLook<'_>) -> Result<(), Error> {
        let (dpi, size) = self.surface.scale_and_size();
        let scale = DpiScale::from_dots_per_inch(dpi);
        let across = LogicalSize { width: scale.physical_to_logical(size.width as i32), height: scale.physical_to_logical(size.height as i32) };
        self.view.set_window(self.handle.is_foreground(), self.handle.is_maximized());
        let (still, scale) = ((self.base.width(), self.base.height()), self.view.capture_scale());
        let base = BaseStill { key: Self::key_of(self.serial), size: still, bgra: self.base.bytes(), scale };
        let scene = EditorScene { document: &self.document, base };
        let view = &mut self.view;
        self.surface.draw(render_device, look.palette.surface_base, |context| draw_snap_editor(context, look, view, across, &scene))?;
        self.follow_caption();
        Ok(())
    }

    /// Hand the hit test the caption map once the caption may answer.
    fn follow_caption(&mut self) {
        self.caption_ready = self.arrival.caption_ready(Instant::now(), double_click_time());
        let (dpi, size) = self.surface.scale_and_size();
        let map = match self.caption_ready {
            true => caption_map(size.width, dpi, &self.view.caption_controls()),
            false => CaptionHitMap::default(),
        };
        self.handle.set_caption_hit_map(map);
    }

    /// Take a new client size and scale; a minimized window keeps its own.
    fn resize(&mut self, size: PhysicalSize, dpi: u32, render_device: &RenderDevice) -> Result<(), Error> {
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        self.surface.resize(size, dpi)?;
        self.view.set_dpi(dpi);
        self.icon.follow(self.handle, dpi, render_device);
        Ok(())
    }
}

impl SnapEditors {
    /// Whether `window` is an editor's.
    pub(super) fn holds(&self, window: WindowHandle) -> bool {
        self.open.iter().any(|editor| editor.handle == window)
    }

    fn find(&self, window: WindowHandle) -> Option<&EditorInstance> {
        self.open.iter().find(|editor| editor.handle == window)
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

    /// Move every editor's surface onto `render_device`, which holds none of
    /// the stills: each is uploaded again from the pixels the editor keeps,
    /// and the paths built for the old device go.
    pub(super) fn rebind(&mut self, render_device: &RenderDevice) -> Result<(), crate::render::Error> {
        self.open.iter_mut().try_for_each(|editor| {
            editor.surface.rebind(render_device)?;
            editor.view.forget_paths();
            render_device.upload_big_image(EditorInstance::key_of(editor.serial), &editor.base)
        })?;
        self.tip.rebind(render_device)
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
        let look = EditorLook {
            palette: &self.settings.palette,
            style: self.settings.effective.look.start_style,
            catalog: self.catalog(),
        };
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        let drawn = editor.draw(&self.render_device, look);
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
        self.follow_text_carets();
        self.drop_editor_tip();
    }

    /// The editor `window` took a new client size or scale: it draws at it.
    pub(super) fn on_snap_editor_resize(&mut self, window: WindowHandle, size: PhysicalSize, dpi: u32) {
        self.drop_editor_tip();
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        if let Err(error) = editor.resize(size, dpi, &self.render_device) {
            self.note_render_failure("Hexsnap editor resize failed", &error);
        }
        self.draw_snap_editor(window);
        self.follow_text_caret(window, true);
    }

    /// Close the editor `window` is, and only it; its button goes.
    pub(super) fn close_snap_editor(&mut self, window: WindowHandle) {
        self.drop_editor_tip();
        window.place_system_caret(None);
        let device = &self.render_device;
        self.snap_editors.open.retain(|editor| {
            let stays = editor.handle != window;
            if !stays {
                device.release_big_image(EditorInstance::key_of(editor.serial));
            }
            stays
        });
        self.refresh_window_lists();
    }

    /// Close every editor, as quitting begins.
    pub(super) fn close_snap_editors(&mut self) {
        if !self.snap_editors.open.is_empty() {
            self.drop_editor_tip();
            for editor in self.snap_editors.open.drain(..) {
                editor.handle.place_system_caret(None);
                self.render_device.release_big_image(EditorInstance::key_of(editor.serial));
            }
            self.refresh_window_lists();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::still_refused;

    #[test]
    fn a_refused_editor_asks_for_attention_until_it_has_been_in_front() {
        assert!(still_refused(true, false), "Windows kept the foreground: its button flashes");
        assert!(!still_refused(true, true), "once in front it stops, for good");
        assert!(!still_refused(false, false), "never refused: never asks");
    }
}
