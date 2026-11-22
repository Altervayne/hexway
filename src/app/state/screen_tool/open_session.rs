//! Opening a session with the frames back: one overlay per frame, each
//! drawing its first frame, opaque, before it shows. The overlay under the
//! pointer shows last and takes the keyboard; when Windows refuses it the
//! foreground, Esc is taken as a hotkey for the session. A frame that could
//! not be grabbed, whole, or an overlay that could not be made, gives the
//! whole trigger up with the focus back. Once they show, Hexsnap asks for
//! the frames' visual boxes, so the overlay never waits on them.

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::{ActiveTool, ToolKind};
use super::cues::Cues;
use super::overlay::OverlayInstance;
use super::session_host::{Session, Waiting};
use super::snap_boxes::SnapBoxes;
use crate::platform::{EscapeHotkey, GrabFailure, ImagePixels, cursor_position};
use crate::screen_tools::{
    Frame, FrameSet, Loupe, PickTool, PreRecord, SessionInput, SessionState, SnapOffer, SnapTool, SpanTool,
    VirtualPoint, drag_threshold,
};
use crate::ui::BarState;

/// The device key of one screen's frame in one session.
pub(super) fn frame_key(serial: u64, index: usize) -> u64 {
    (serial << 8) | index as u64
}

impl AppState {
    /// Make an overlay per frame, draw each one's first frame, show them all
    /// and give the one under the pointer the keyboard. With the render
    /// device lost nothing could draw: the trigger is given up.
    pub(super) fn open_session(&mut self, waiting: Waiting, grabbed: Vec<Result<ImagePixels, GrabFailure>>) {
        let opening = waiting.snap_opening(&self.screen_tool.snap);
        let Waiting { ticket, monitors, return_to, held_at_open, kind, windows, fullscreen, .. } = waiting;
        let serial = ticket.serial;
        if self.render_device_lost {
            eprintln!("hexway: the render device is lost, so the screen tool stays closed");
            return self.abandon_grab(return_to);
        }
        let mut frames = Vec::with_capacity(monitors.len());
        for (monitor, grab) in monitors.iter().zip(grabbed) {
            let origin = VirtualPoint { x: monitor.bounds.left, y: monitor.bounds.top };
            let pixels = match grab {
                Ok(pixels) => pixels,
                Err(failure) => {
                    eprintln!("hexway: a screen could not be frozen: {failure}");
                    return self.abandon_grab(return_to);
                }
            };
            let (width, height) = (pixels.width(), pixels.height());
            match Frame::new(origin, width, height, monitor.dpi, pixels) {
                Some(frame) => frames.push(frame),
                None => {
                    eprintln!("hexway: a frozen screen was not whole");
                    return self.abandon_grab(return_to);
                }
            }
        }
        let frames = FrameSet::new(frames);
        if let Some(screen) = fullscreen {
            return self.take_fullscreen(&frames, (screen, &monitors), return_to);
        }
        let mut overlays: Vec<OverlayInstance> = Vec::with_capacity(monitors.len());
        for (index, (monitor, frame)) in monitors.iter().zip(frames.frames()).enumerate() {
            match OverlayInstance::new(&self.render_device, monitor, frame_key(serial, index), frame.pixels()) {
                Ok(overlay) => overlays.push(overlay),
                Err(error) => {
                    eprintln!("hexway: an overlay could not be made: {error}");
                    overlays.iter().for_each(|overlay| self.render_device.release_frame(overlay.frame_key));
                    self.render_device.release_frame(frame_key(serial, index));
                    return self.abandon_grab(return_to);
                }
            }
        }
        // A module's own program opens no settings: its bars show no link to
        // every shortcut.
        if self.role.is_module() {
            overlays.iter_mut().for_each(|overlay| overlay.bar = BarState::without_link());
        }
        let pointer = cursor_position().map(|point| VirtualPoint { x: point.x, y: point.y });
        let bar_on = pointer.and_then(|at| overlays.iter().position(|overlay| overlay.screen().contains(at))).unwrap_or(0);
        let (ruler, picker) = (self.screen_tool.ruler, self.screen_tool.picker);
        if kind == ToolKind::Snap {
            // Read off the UI thread; the bar takes the answer when it lands.
            self.look_at_sound();
        }
        let (tool, loupe_on) = match kind {
            ToolKind::Span => (ActiveTool::Span(SpanTool::new(ruler.mode, ruler.unit, ruler.snapping)), false),
            ToolKind::Pick => (ActiveTool::Pick(PickTool::new(picker.sample_size)), true),
            ToolKind::Snap => {
                let start = &self.screen_tool.snap;
                let (kind, mode, delay) = opening;
                // Text always can be taken; a missing recognition language is
                // said once read.
                let offer = SnapOffer { screens: frames.frames().len(), text: true, video: true };
                let mut tool = SnapTool::new(kind, mode, offer, delay).with_snapping(start.snapping);
                // The offer as last read; a fresher one reaches the bar when it lands.
                let pre = PreRecord::from_settings(start.record.countdown, start.record.tracks, self.sound_offer());
                tool.set_pre_record(pre.with_cursor(start.record.pointer, start.record.clicks));
                (ActiveTool::Snap(Box::new(tool)), start.loupe)
            }
        };
        let (windows, titles) = windows;
        self.screen_tool.session = Some(Session {
            state: SessionState::new(held_at_open, drag_threshold(overlays[bar_on].dpi)),
            tool,
            loupe: Loupe::new(loupe_on, picker.zoom),
            pointer: None,
            frames,
            boxes: SnapBoxes::awaiting(serial),
            overlays,
            return_to,
            escape: None,
            activated: false,
            bar_on,
            entering: true,
            cues: Cues::default(),
            hdr_screens: None,
            kept: None,
            copied: None,
            windows,
            titles,
        });
        if let Some(point) = pointer {
            self.feed_session(SessionInput::Moved { point, buttons_held: held_at_open });
        }
        for index in 0..monitors.len() {
            self.draw_overlay(index);
        }
        self.show_overlays();
        self.request_boxes();
    }

    /// Show every overlay, the one the bar is on last and activated.
    fn show_overlays(&mut self) {
        let host = self.host.handle();
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        session.entering = false;
        for (index, overlay) in session.overlays.iter().enumerate() {
            if index != session.bar_on {
                overlay.window.show();
            }
        }
        let front = &session.overlays[session.bar_on];
        front.window.show_activated();
        front.handle.take_keyboard_focus();
        session.activated = front.handle.is_foreground();
        if !session.activated {
            session.escape = EscapeHotkey::register(host).ok();
            eprintln!("hexway: the overlay could not take the focus; the pointer, Close and Esc still close it");
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::frame_key;

    #[test]
    fn each_screen_of_each_session_has_its_own_frame_key() {
        assert_ne!(frame_key(1, 0), frame_key(1, 1));
        assert_ne!(frame_key(1, 0), frame_key(2, 0));
        assert_eq!(frame_key(3, 2), 0x302);
    }
}
