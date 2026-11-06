//! Freezing the screens again under an open session (R, or the bar's
//! Refresh), so a pick can be taken from what changed since: a video's next
//! frame, a menu opened in the app beneath. The overlays are left out of
//! captures, so the grab sees the desktop as the person does; the answer
//! replaces every frame at once, or none if any screen could not be grabbed
//! whole or no longer matches. A screen added, removed or rescaled meanwhile
//! ends the session as it always does. Where Windows could not leave an
//! overlay out of captures, a new grab would hold the overlays themselves, so
//! the session never freezes again.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ActiveTool;
use super::capture::{GrabRequest, GrabTicket};
use super::snap_boxes::SnapBoxes;
use crate::platform::{GrabFailure, ImagePixels};
use crate::screen_tools::{Frame, FrameSet, VirtualPoint};

/// Whether a new grab is safe: there are overlays, and every one is left out
/// of captures.
fn grab_is_clean(excluded: impl IntoIterator<Item = bool>) -> bool {
    let mut any = false;
    excluded.into_iter().all(|left_out| {
        any = true;
        left_out
    }) && any
}

/// Whether a freeze asked for at `asked` is still waited for at `now`: a
/// second request then does nothing.
fn in_flight(asked: Option<GrabTicket>, now: Instant) -> bool {
    asked.is_some_and(|ticket| !ticket.expired(now))
}

/// Put `new` on the device one by one with `upload`. If any fails, those
/// already put are replaced by `old` again and the error comes back, so the
/// device holds every new frame or every old one.
fn upload_all_or_none<Item, Failure>(
    old: &[Item],
    new: &[Item],
    mut upload: impl FnMut(usize, &Item) -> Result<(), Failure>,
) -> Result<(), Failure> {
    for (index, item) in new.iter().enumerate() {
        if let Err(failure) = upload(index, item) {
            for (done, earlier) in old.iter().enumerate().take(index) {
                let _ = upload(done, earlier);
            }
            return Err(failure);
        }
    }
    Ok(())
}

impl AppState {
    /// Ask for a new freeze of every screen the session holds. One already
    /// asked for, and not yet given up on, is waited for instead, and nothing
    /// is asked where an overlay shows in captures.
    pub(super) fn request_refreeze(&mut self) {
        let now = Instant::now();
        if in_flight(self.screen_tool.refreezing, now) {
            return;
        }
        let Some(session) = self.screen_tool.session.as_ref() else {
            return;
        };
        if !grab_is_clean(session.overlays.iter().map(|overlay| overlay.excluded)) {
            return;
        }
        let screens = session.overlays.iter().map(|overlay| overlay.bounds).collect();
        if !self.ensure_capture_worker() {
            return;
        }
        self.screen_tool.serial += 1;
        let serial = self.screen_tool.serial;
        if !self.screen_tool.capture.as_ref().is_some_and(|worker| worker.request(GrabRequest { serial, screens })) {
            eprintln!("hexway: the capture worker stopped");
            self.screen_tool.capture = None;
            return;
        }
        self.screen_tool.refreezing = Some(GrabTicket::new(serial, now));
    }

    /// The new freeze, grab `serial`, is back: its frames replace the
    /// session's, on the device too, and every overlay draws them. The
    /// pointer's colour is read again; Hexsnap's boxes of the old frames go
    /// with them, and the new frames' are asked for.
    pub(super) fn replace_frames(&mut self, serial: u64, grabbed: Vec<Result<ImagePixels, GrabFailure>>) {
        let Some(session) = self.screen_tool.session.as_mut() else {
            return;
        };
        let mut frames = Vec::with_capacity(grabbed.len());
        for (old, grab) in session.frames.frames().iter().zip(grabbed) {
            let bounds = old.bounds();
            let origin = VirtualPoint { x: bounds.left, y: bounds.top };
            let made = grab
                .ok()
                .and_then(|pixels| Frame::new(origin, pixels.width(), pixels.height(), old.dpi(), pixels))
                .filter(|frame| frame.bounds() == bounds);
            match made {
                Some(frame) => frames.push(frame),
                None => return eprintln!("hexway: the screens could not be frozen again, so the earlier freeze stays"),
            }
        }
        if frames.len() != session.overlays.len() {
            return eprintln!("hexway: the screens could not be frozen again, so the earlier freeze stays");
        }
        let device = &self.render_device;
        let uploaded = {
            let old: Vec<&ImagePixels> = session.frames.frames().iter().map(|frame| frame.pixels()).collect();
            let new: Vec<&ImagePixels> = frames.iter().map(|frame| frame.pixels()).collect();
            let overlays = &session.overlays;
            upload_all_or_none(&old, &new, |index, pixels| device.upload_frame(overlays[index].frame_key, pixels))
        };
        if let Err(error) = uploaded {
            self.note_render_failure("the screens could not be frozen again", &error);
            return self.invalidate_overlays();
        }
        (session.frames, session.boxes) = (FrameSet::new(frames), SnapBoxes::awaiting(serial));
        if let ActiveTool::Pick(tool) = &mut session.tool {
            tool.refreshed(&session.frames);
        }
        self.with_snap(|tool, desk, _| tool.take_boxes(desk));
        self.request_boxes();
        self.flash_frame();
        self.invalidate_overlays();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{grab_is_clean, in_flight, upload_all_or_none};
    use crate::app::state::screen_tool::capture::{GRAB_DEADLINE, GrabTicket};
    use std::time::{Duration, Instant};

    #[test]
    fn a_new_grab_is_clean_only_when_every_overlay_is_left_out_of_captures() {
        assert!(grab_is_clean([true, true]));
        assert!(!grab_is_clean([true, false]), "one overlay would show in the grab");
        assert!(!grab_is_clean([false]));
        assert!(!grab_is_clean([]), "no overlay, nothing to freeze under");
    }

    #[test]
    fn a_second_request_while_one_is_in_flight_is_ignored_until_it_is_given_up_on() {
        let asked = Instant::now();
        let ticket = Some(GrabTicket::new(4, asked));
        assert!(!in_flight(None, asked));
        assert!(in_flight(ticket, asked + Duration::from_millis(500)), "waited for");
        assert!(!in_flight(ticket, asked + GRAB_DEADLINE + Duration::from_millis(1)), "given up on: ask again");
    }

    #[test]
    fn the_device_holds_every_new_frame_or_every_old_one() {
        let old = ["old0", "old1", "old2"];
        let new = ["new0", "new1", "new2"];
        let mut device = old;
        let all = upload_all_or_none(&old, &new, |index, item| {
            device[index] = item;
            Ok::<(), ()>(())
        });
        assert!(all.is_ok());
        assert_eq!(device, new);

        let mut device = old;
        let failed = upload_all_or_none(&old, &new, |index, item| {
            if index == 2 && *item == "new2" {
                return Err("lost");
            }
            device[index] = item;
            Ok(())
        });
        assert_eq!(failed, Err("lost"));
        assert_eq!(device, old, "the two that went up were put back");
    }
}
