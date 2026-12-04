//! The window a recording opens in once its player is ready: the editor on
//! its first frame, hidden until it has drawn once, then shown and asked for
//! the foreground as a still's is; or the window that says the recording
//! cannot be edited, which holds only its file for Open and Show in folder.

// -- Crate Imports --
use super::super::super::AppState;
use super::super::super::settings_windows::centred_client;
use super::super::EditorInstance;
use super::super::edit_worker::look;
use super::editing::VideoEditing;
use super::open::{Opening, VideoRequest, room_of};
use crate::config::{hexsnap_state_path, load_editor_state};
use crate::platform::{ImagePixels, Monitor, ScreenRectangle, WindowHandle};
use crate::screen_tools::Document;
use crate::ui::copy::SNAP_EDITOR_TITLE;
use crate::ui::{CANNOT_EDIT_SIZE, EditorView, VideoView, minimum_size_video, open_size_video};

/// The screen centring reads only the work area and the scale.
fn screen_of((work_area, dpi): (ScreenRectangle, u32)) -> Monitor {
    Monitor { device_name: String::new(), bounds: work_area, work_area, is_primary: false, dpi }
}

impl AppState {
    /// Open the editor on a recording whose player gave its first frame.
    pub(super) fn open_video_window(&mut self, opening: Opening) {
        let Opening { request, player, screen, frame, .. } = opening;
        let facts = player.state().facts;
        let (Some(facts), Some(frame)) = (facts, frame) else {
            return self.open_cannot_edit(request, screen);
        };
        let picture = (facts.width, facts.height);
        let document = match Document::new_video(picture.0, picture.1, facts.duration_ms) {
            Ok(document) => document,
            Err(refusal) => {
                eprintln!("hexway: the video editor does not open a recording of {} x {}: {refusal:?}", picture.0, picture.1);
                return self.open_cannot_edit(request, screen);
            }
        };
        let (room, dpi) = (room_of(screen), screen.1);
        let client = centred_client(&screen_of(screen), open_size_video(picture, dpi, room));
        let state = load_editor_state(hexsnap_state_path().as_deref());
        let frame_size = (frame.pixels.width(), frame.pixels.height());
        let view = EditorView::restored_video(&state, picture, dpi, VideoView::editing(frame_size, !facts.has_sound, true));
        let title = self.catalog().text(SNAP_EDITOR_TITLE);
        let serial = self.snap_editors.take_serial();
        if let Err(error) = self.render_device.upload_big_image(EditorInstance::key_of(serial), &frame.pixels) {
            eprintln!("hexway: the video editor could not hold its first frame: {error}");
            return self.open_cannot_edit(request, screen);
        }
        let made = EditorInstance::new(&self.render_device, (client, dpi), (title, serial), (None, view, minimum_size_video(room)), (document, frame.pixels));
        match made {
            Ok(mut editor) => {
                let file = look(&request.path);
                editor.video = Some(VideoEditing::new(Some(player), request.path, frame_size).known(request.history.clone(), file));
                let window = editor.handle;
                self.snap_editors.open.push(editor);
                if let Some(id) = request.history {
                    self.entry_edits.note(id, serial, &self.snap_editors);
                }
                self.show_video_window(window, request.from_chip);
            }
            Err(error) => {
                self.render_device.release_big_image(EditorInstance::key_of(serial));
                eprintln!("hexway: the video editor could not open: {error}");
            }
        }
    }

    /// Open the window that says the recording of `request` cannot be edited.
    pub(super) fn open_cannot_edit(&mut self, request: VideoRequest, screen: (ScreenRectangle, u32)) {
        let dpi = screen.1;
        let client = centred_client(&screen_of(screen), CANNOT_EDIT_SIZE);
        let state = load_editor_state(hexsnap_state_path().as_deref());
        let (Some(base), Ok(document)) = (ImagePixels::new(1, 1, vec![0; 4]), Document::new(1, 1)) else {
            return eprintln!("hexway: the window that says a recording cannot be edited could not be made");
        };
        let title = self.catalog().text(SNAP_EDITOR_TITLE);
        let serial = self.snap_editors.take_serial();
        if let Err(error) = self.render_device.upload_big_image(EditorInstance::key_of(serial), &base) {
            return eprintln!("hexway: the window that says a recording cannot be edited could not hold its picture: {error}");
        }
        let view = EditorView::restored_cannot_edit(&state, dpi);
        match EditorInstance::new(&self.render_device, (client, dpi), (title, serial), (None, view, CANNOT_EDIT_SIZE), (document, base)) {
            Ok(mut editor) => {
                editor.video = Some(VideoEditing::new(None, request.path, (0, 0)));
                let window = editor.handle;
                self.snap_editors.open.push(editor);
                self.show_video_window(window, request.from_chip);
            }
            Err(error) => {
                self.render_device.release_big_image(EditorInstance::key_of(serial));
                eprintln!("hexway: the window that says a recording cannot be edited could not open: {error}");
            }
        }
    }

    /// Draw a video window once, show it in front, and let go of the chip it
    /// was asked from.
    fn show_video_window(&mut self, window: WindowHandle, from_chip: bool) {
        self.draw_snap_editor(window);
        self.show_snap_editor(window);
        self.video_edit_done(from_chip);
    }
}
