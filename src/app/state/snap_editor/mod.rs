//! The Hexsnap editor's windows: one per capture handed to it, each an
//! ordinary window on the settings window's frame, with its own surface on
//! the shared device. A window holds the editor's chrome (`EditorView`): its
//! title bar, tool rail, property strip and status bar, armed as the last
//! session left them. The band drags it and its buttons minimize, maximize
//! and close it, as Esc, Ctrl+W, Alt+F4, its button's menu on Hexway's bar
//! and a close from outside do: each closes that window and only it, through
//! the one close request, which asks first while it holds edits; quitting
//! asks of each edited one in turn, then closes them all (`closing`). Each
//! has its own button on Hexway's bar, which asks for attention while
//! Windows keeps the foreground from it. A window may be over a recording
//! instead of a still: it holds the player that plays it and the exports of
//! what was edited (`video`). Field
//! order is drop order, so the surface releases before the window is
//! destroyed.

// Submodules.
mod arrival;
mod caption;
mod closing;
mod draw;
mod edit_worker;
mod flatten;
mod history;
mod input;
mod introduction;
mod keys;
mod open;
mod output;
mod pick;
#[cfg(test)]
mod plate_trial_tests;
mod pointer;
mod tip;
mod video;

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::settings_instance::fallback_size;
use crate::app::own_window_icon::OwnWindowIcon;
use crate::config::ModuleSet;
use crate::error::Error;
use crate::platform::{
    ImagePixels, OwnIconKind, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_settings_window,
};
use crate::render::{LogicalSize, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::screen_tools::{Document, VirtualPoint};
use crate::ui::EditorView;
use arrival::Arrival;
pub(super) use open::EditorCapture;
pub(super) use pointer::grip_pointer;
pub(super) use video::VideoRequest;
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
    /// The modules the install has, in a module's own program too, and the
    /// editor picking its ink.
    installed: ModuleSet,
    picking: Option<WindowHandle>,
    /// A quit waiting on the editors: an output to end, or an answer.
    walk: Option<closing::QuitWalk>,
    /// Where the one-time line naming the "After a capture" setting stands.
    introduction: introduction::Introduction,
    /// The recordings waiting on their players before a window opens.
    video_opens: video::VideoOpens,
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
    /// The person chose Discard: it closes with nothing written.
    discarded: bool,
    /// A close came while an output was under way: it is asked again once
    /// the output ends.
    close_after: bool,
    /// The recording it edits and the player that plays it, when the
    /// document is over a video.
    video: Option<video::VideoEditing>,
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
        let mut icon = OwnWindowIcon::of(OwnIconKind::Hexsnap);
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
            discarded: false,
            close_after: false,
            video: None,
            _window: window,
            icon,
        })
    }

    /// The key the device holds editor `serial`'s still under.
    fn key_of(serial: u32) -> u64 {
        u64::from(serial)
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

    /// The window of each open editor.
    pub(super) fn windows(&self) -> impl Iterator<Item = WindowHandle> + '_ {
        self.open.iter().map(|editor| editor.handle)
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
    /// The foreground moved among Hexway's windows: an editor in front no
    /// longer asks for attention, and each draws its Close cell as active
    /// or not.
    pub(super) fn follow_snap_editors_front(&mut self) {
        for editor in &mut self.snap_editors.open {
            editor.refused = still_refused(editor.refused, editor.handle.is_foreground());
            editor.pause_if_behind();
            editor.follow_replace_offer();
            editor.handle.invalidate_all();
        }
        self.follow_text_carets();
        self.drop_editor_tip();
        self.ask_clipboard_follows();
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
