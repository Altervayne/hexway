//! Bringing a preview up and taking it down. A preview, or a pinned app's
//! name tip, rises from the bar, or takes the place of the one up now at
//! once; its thumbnails show only once it has arrived. It fades on close,
//! its thumbnails gone on the first frame, since a thumbnail cannot fade.

// -- Crate Imports --
use super::AppState;
use super::start_lifecycle::slide_offset;
use super::timers::FLYOUT_MOTION_TIMER;
use crate::app::windows::bar_place::pin_name;
use crate::app::windows::preview_rules::PreviewMotion;
use crate::platform::WindowHandle;
use crate::render::{Easing, MotionScale, Presence, Timing};
use crate::ui::{WindowButtonHit, WindowFlyout};

/// How a preview arrives and leaves.
const OPEN_TIMING: Timing = Timing::new(200, Easing::Decelerate);
const CLOSE_TIMING: Timing = Timing::new(120, Easing::Accelerate);

impl AppState {
    /// Bring up the preview of `key` on `bar`, its pin's name when it has
    /// no window, or a hive's card: rising from the bar when `rise`, else in
    /// place of the one up now.
    pub(super) fn open_preview(&mut self, bar: WindowHandle, key: u64, rise: bool) {
        let style = self.settings.effective.look.start_style;
        let catalog = self.catalog();
        let hive = self.hive_of_key(key);
        let card = hive.as_ref().map(|hive| {
            WindowFlyout::hive_card(self.hive_card_rows(hive), style, &hive.id, catalog)
        });
        let flyout = if let Some(card) = card {
            card
        } else {
            let Some(slot) = self.slot_on(bar, key) else {
                return;
            };
            if slot.windows.is_empty() {
                let pins = self.settings.session.store().pins();
                let Some(pin) = slot.pin.and_then(|index| pins.get(index)) else {
                    return;
                };
                WindowFlyout::tip(&pin_name(pin), style, catalog)
            } else {
                let rows = self.picker_rows(bar, &slot);
                let active = self.windows.model.active().map(|entry| entry.bits());
                let mark =
                    active.and_then(|bits| slot.windows.iter().position(|window| *window == bits));
                WindowFlyout::preview(rows, style, mark, self.card_layout(bar), catalog)
            }
        };
        self.show_passive_flyout(bar, key, flyout, rise);
        match hive {
            Some(hive) if self.flyout.visible => self.underline_hive_members(bar, &hive),
            _ => self.clear_member_underline(),
        }
    }

    /// Show `flyout` beside `key`'s button on `bar`, never focused, rising
    /// when `rise` asks and motion allows.
    pub(super) fn show_passive_flyout(&mut self, bar: WindowHandle, key: u64, flyout: WindowFlyout, rise: bool) {
        let was_up = self.flyout.visible;
        self.end_preview_motion();
        self.flyout.thumbnails.clear();
        self.flyout.preview.refused.clear();
        self.flyout.flyout = Some(flyout);
        self.flyout.opened_for = Some((bar, WindowButtonHit::Slot(key)));
        self.flyout.return_to = None;
        self.flyout.handle.set_activatable(false);
        let motion = self.motion_scale;
        let rises = rise && !was_up && motion != MotionScale::Off;
        self.flyout.preview.motion = PreviewMotion::opened(rises);
        let presence = if rises {
            Presence::ShowFrom {
                offset: slide_offset(self.bar_edge(bar)),
                timing: OPEN_TIMING,
            }
        } else {
            Presence::Rest(1.0)
        };
        self.place_and_draw_flyout();
        if !self.flyout.visible {
            return;
        }
        let shown = self
            .flyout
            .surface
            .set_presence(presence, motion)
            .and_then(|()| self.flyout.surface.commit());
        if shown.is_err() {
            self.close_flyout(false);
            return;
        }
        self.flyout.window.show();
        if rises {
            let _ = self
                .host
                .handle()
                .start_interval_timer(FLYOUT_MOTION_TIMER, OPEN_TIMING.duration);
        }
    }

    /// The preview goes: its thumbnails at once, then the panel fades.
    pub(super) fn close_preview(&mut self) {
        if self.preview_showing().is_none() {
            return;
        }
        self.flyout.thumbnails.clear();
        let motion = self.motion_scale;
        if motion == MotionScale::Off {
            self.close_flyout(false);
            return;
        }
        self.flyout.preview.motion.fade();
        let faded = self
            .flyout
            .surface
            .set_presence(Presence::FadeOut(CLOSE_TIMING), motion)
            .and_then(|()| self.flyout.surface.commit());
        let armed = self
            .host
            .handle()
            .start_interval_timer(FLYOUT_MOTION_TIMER, CLOSE_TIMING.duration);
        if faded.is_err() || armed.is_err() {
            self.close_flyout(false);
        }
    }
}
