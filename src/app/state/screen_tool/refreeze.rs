//! Freezing the screens again under an open session (R, or the bar's
//! Refresh), so a pick can be taken from what changed since: a video's next
//! frame, a menu opened in the app beneath. The overlays show in captures
//! as any window does; for the grab alone every one is left out, composed
//! away before the grab is asked for, and put back when the answer lands, the
//! wait runs out or the session ends. The answer replaces every frame at
//! once, or none if any screen could not be grabbed whole or no longer
//! matches. A screen added, removed or rescaled meanwhile ends the session as
//! it always does. Where Windows refuses to leave an overlay out, a new grab
//! would hold the overlays themselves, so nothing is asked.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::GRAB_DEADLINE_TIMER;
use super::active_tool::ActiveTool;
use super::capture::{GRAB_DEADLINE, GrabRequest, GrabTicket};
use super::snap_boxes::SnapBoxes;
use crate::platform::{GrabFailure, ImagePixels, flush_composition, set_capture_exclusion};
use crate::screen_tools::{Frame, FrameSet, VirtualPoint};

/// Leave every item out of captures with `set`, which says whether Windows
/// took it. A refusal puts back those already left out and returns false;
/// so does no item at all, with nothing to freeze under.
fn exclude_all<Item>(items: &[Item], mut set: impl FnMut(&Item, bool) -> bool) -> bool {
    let all = !items.is_empty() && items.iter().all(|item| set(item, true));
    if !all {
        restore_all(items, set);
    }
    all
}

/// Put every item back in captures with `set`, none skipped for another's
/// refusal. Returns how many refused.
fn restore_all<Item>(items: &[Item], mut set: impl FnMut(&Item, bool) -> bool) -> usize {
    items.iter().filter(|item| !set(*item, false)).count()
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
    /// asked for, and not yet given up on, is waited for instead. The tips go,
    /// every overlay is left out of captures, and the screen composes without
    /// them before the grab is asked for, as the session's first grab does
    /// with what it hides; nothing is asked when Windows refuses one overlay.
    /// The overlays stay shown and keep their input throughout.
    pub(super) fn request_refreeze(&mut self) {
        let now = Instant::now();
        if in_flight(self.screen_tool.refreezing, now) || !self.ensure_capture_worker() {
            return;
        }
        let Some(screens) = self.screen_tool.session.as_ref().map(|session| session.overlays.iter().map(|overlay| overlay.bounds).collect::<Vec<_>>())
        else {
            return;
        };
        self.drop_overlay_tip();
        self.hide_chip_tip();
        if !self.leave_overlays_out() {
            return eprintln!("hexway: Windows could not leave an overlay out of captures, so the screens stay frozen as they are");
        }
        self.screen_tool.serial += 1;
        let serial = self.screen_tool.serial;
        if !self.screen_tool.capture.as_ref().is_some_and(|worker| worker.request(GrabRequest { serial, screens })) {
            eprintln!("hexway: the capture worker stopped");
            self.screen_tool.capture = None;
            return self.put_overlays_back();
        }
        self.screen_tool.refreezing = Some(GrabTicket::new(serial, now));
        self.arm_refreeze_deadline(GRAB_DEADLINE);
    }

    /// Leave every overlay of the session out of captures and wait until the
    /// screen composes without them. The change crosses to the compositor and
    /// may land a pass after the one that follows it, so the wait is two
    /// passes; with no compositor to answer, nothing waits. Returns false,
    /// every overlay back in captures, when Windows refuses one or there is
    /// none.
    pub(super) fn leave_overlays_out(&self) -> bool {
        let Some(session) = self.screen_tool.session.as_ref() else {
            return false;
        };
        if !exclude_all(&session.overlays, |overlay, left_out| set_capture_exclusion(&overlay.window, left_out)) {
            return false;
        }
        let _ = flush_composition();
        let _ = flush_composition();
        true
    }

    /// Every overlay of the session shows in captures again.
    fn put_overlays_back(&self) {
        let Some(session) = self.screen_tool.session.as_ref() else {
            return;
        };
        let stuck = restore_all(&session.overlays, |overlay, left_out| set_capture_exclusion(&overlay.window, left_out));
        if stuck > 0 {
            eprintln!("hexway: Windows kept {stuck} overlay(s) out of captures");
        }
    }

    /// The freeze asked for is over, answered or not: the overlays show in
    /// captures again.
    pub(super) fn end_refreeze(&mut self) {
        self.screen_tool.refreezing = None;
        self.put_overlays_back();
    }

    /// Wake at the freeze's deadline. With no timer to wake it, the freeze
    /// is given up on at once, so the overlays never stay left out.
    fn arm_refreeze_deadline(&mut self, wait: Duration) {
        if self.host.handle().start_interval_timer(GRAB_DEADLINE_TIMER, wait.max(Duration::from_millis(1))).is_err() {
            eprintln!("hexway: the wait for the new freeze has no deadline, so it is given up on");
            self.end_refreeze();
        }
    }

    /// The deadline may have passed: a freeze given up on ends here, and one
    /// still waited for wakes the timer again. Returns whether one is waited
    /// for.
    pub(super) fn settle_refreeze(&mut self, now: Instant) -> bool {
        let Some(ticket) = self.screen_tool.refreezing else {
            return false;
        };
        if ticket.expired(now) {
            self.end_refreeze();
            return false;
        }
        self.arm_refreeze_deadline(ticket.remaining(now));
        self.screen_tool.refreezing.is_some()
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
    use super::{exclude_all, in_flight, restore_all, upload_all_or_none};
    use crate::app::state::screen_tool::capture::{GRAB_DEADLINE, GrabTicket};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    type Left = Rc<RefCell<Vec<bool>>>;

    /// Overlays by number: whether each is left out of captures now, and the
    /// setter, which refuses to leave out the ones `refuses` names.
    fn windows(refuses: &'static [usize]) -> (Left, impl Fn(&usize, bool) -> bool) {
        let left_out = Rc::new(RefCell::new(vec![false; 3]));
        let shared = Rc::clone(&left_out);
        let set = move |index: &usize, on: bool| {
            if on && refuses.contains(index) {
                return false;
            }
            shared.borrow_mut()[*index] = on;
            true
        };
        (left_out, set)
    }

    #[test]
    fn a_grab_asks_every_overlay_out_of_captures_and_the_answer_puts_them_back() {
        let (state, set) = windows(&[]);
        assert!(exclude_all(&[0, 1, 2], &set));
        assert_eq!(*state.borrow(), [true, true, true], "composed away before the grab");
        assert_eq!(restore_all(&[0, 1, 2], &set), 0);
        assert_eq!(*state.borrow(), [false, false, false], "none stays out after the answer");
    }

    #[test]
    fn one_refusal_refuses_the_grab_and_leaves_no_overlay_out_of_captures() {
        let (state, set) = windows(&[1]);
        assert!(!exclude_all(&[0, 1, 2], &set));
        assert_eq!(*state.borrow(), [false, false, false], "the first one is put back");
        assert!(!exclude_all::<usize>(&[], &set), "no overlay, nothing to freeze under");
    }

    #[test]
    fn a_session_closed_before_the_answer_has_no_overlay_left_to_put_back() {
        let (_, set) = windows(&[]);
        assert_eq!(restore_all::<usize>(&[], &set), 0);
    }

    #[test]
    fn putting_back_skips_none_for_another_s_refusal() {
        let state = RefCell::new(vec![true, true, true]);
        let refused = restore_all(&[0, 1, 2], |index: &usize, on| {
            if *index == 0 {
                return false;
            }
            state.borrow_mut()[*index] = on;
            true
        });
        assert_eq!(refused, 1);
        assert_eq!(*state.borrow(), [true, false, false]);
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
