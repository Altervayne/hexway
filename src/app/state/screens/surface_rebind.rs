//! The windows that float by the bars, on a rebuilt render device: every
//! notice chip up now (a new screen's, the first pop-out line, keep or
//! revert, Move bar's and the takeover's) moves onto it and draws again by
//! its bar; Identify's numbers start over on it while they show, and go
//! while they fade; a popped-out bar's edge line is made again on it. The
//! notice chips also hide, and show again, around a screen tool's session.

// -- Crate Imports --
use super::super::AppState;
use crate::render::{Error as RenderError, RenderDevice};

/// What a rebuilt device does with Identify's numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IdentifyAfter {
    /// They show: they start over on the new device.
    StartOver,
    /// They fade, or none show: they go.
    Go,
}

/// What a rebuilt device does with `plates` numbers, fading or not.
pub(super) fn identify_after_rebuild(plates: usize, fading: bool) -> IdentifyAfter {
    if plates > 0 && !fading { IdentifyAfter::StartOver } else { IdentifyAfter::Go }
}

impl AppState {
    /// Move every notice chip up now onto `device`.
    pub(in crate::app::state) fn rebind_notices(&mut self, device: &RenderDevice) -> Result<(), RenderError> {
        let screens = &mut self.screens;
        let notices = [
            screens.new_screen_notice.as_mut(),
            screens.pop_out_line.as_mut(),
            screens.guard.as_mut().and_then(|guard| guard.chip.as_mut()),
            screens.moving.as_mut().and_then(|moving| moving.chip.as_mut()),
            self.takeover.chip.as_mut(),
        ];
        for notice in notices.into_iter().flatten() {
            notice.surface.rebind(device)?;
        }
        self.rebind_update_card(device)
    }

    /// Hide every notice chip up now, or show them again, each keeping what
    /// it says: a screen tool's frozen frame never holds one.
    pub(in crate::app::state) fn show_notices(&mut self, shown: bool) {
        let screens = &self.screens;
        let notices = [
            screens.new_screen_notice.as_ref(),
            screens.pop_out_line.as_ref(),
            screens.guard.as_ref().and_then(|guard| guard.chip.as_ref()),
            screens.moving.as_ref().and_then(|moving| moving.chip.as_ref()),
            self.takeover.chip.as_ref(),
        ];
        notices.into_iter().flatten().for_each(|notice| notice.set_shown(shown));
        self.show_update_window(shown);
    }

    /// Whether a notice or a balloon banner stands by a bar now.
    pub(in crate::app::state) fn notice_stands(&self) -> bool {
        let screens = &self.screens;
        screens.new_screen_notice.is_some()
            || screens.pop_out_line.is_some()
            || screens.guard.as_ref().is_some_and(|guard| guard.chip.is_some())
            || screens.moving.as_ref().is_some_and(|moving| moving.chip.is_some())
            || self.takeover.chip.is_some()
            || self.tray.balloons.windows.iter().any(|banner| banner.entered)
    }

    /// Draw every notice chip up now again by its bar, Identify's numbers
    /// and the edge lines, on the device just rebuilt.
    pub(in crate::app::state) fn redraw_floating_surfaces(&mut self) {
        self.redraw_notices();
        match identify_after_rebuild(self.screens.identify.plates.len(), self.screens.identify.fading) {
            IdentifyAfter::StartOver => self.identify_screens(),
            IdentifyAfter::Go => self.screens.identify = super::identify::Identify::default(),
        }
        self.remake_edge_lines();
    }

    /// Draw every notice chip up now again by its bar.
    pub(in crate::app::state) fn redraw_notices(&mut self) {
        let (device, palette, bars) = (&self.render_device, self.settings.palette, &self.bars);
        let screens = &mut self.screens;
        let notices = [
            screens.new_screen_notice.as_mut(),
            screens.pop_out_line.as_mut(),
            screens.guard.as_mut().and_then(|guard| guard.chip.as_mut()),
            screens.moving.as_mut().and_then(|moving| moving.chip.as_mut()),
            self.takeover.chip.as_mut(),
        ];
        let mut failed = None;
        for notice in notices.into_iter().flatten() {
            if let Some(bar) = bars.iter().find(|bar| bar.handle == notice.bar)
                && let Err(error) = notice.place_and_draw(device, &palette, bar)
            {
                failed = Some(error);
            }
        }
        if let Some(error) = failed {
            self.note_render_failure("notice draw failed", &error);
        }
        self.redraw_update_card();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IdentifyAfter, identify_after_rebuild};

    #[test]
    fn identify_starts_over_on_a_new_device_only_while_its_numbers_show() {
        assert_eq!(identify_after_rebuild(2, false), IdentifyAfter::StartOver);
        assert_eq!(identify_after_rebuild(1, false), IdentifyAfter::StartOver, "one screen");
        assert_eq!(identify_after_rebuild(2, true), IdentifyAfter::Go, "a fade on a lost device just ends");
        assert_eq!(identify_after_rebuild(0, false), IdentifyAfter::Go, "nothing showed");
    }
}
