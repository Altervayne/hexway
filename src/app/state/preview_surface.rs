//! Bringing a preview up and taking it down. A preview, or a hive's card,
//! rises from the bar, or takes the place of the one up now at once; its
//! thumbnails show only once it has arrived. It fades on close, its
//! thumbnails gone on the first frame, since a thumbnail cannot fade, and
//! any window its card peeks back at once.

// -- Crate Imports --
use super::AppState;
use super::glass::{panel_glass, swap_in};
use super::start_lifecycle::slide_offset;
use super::surface_exit::SurfaceId;
use super::timers::FLYOUT_MOTION_TIMER;
use crate::app::windows::preview_rules::PreviewMotion;
use crate::platform::WindowHandle;
use crate::render::{MotionScale, Presence};
use crate::ui::motion::PANEL;
use crate::ui::{WindowButtonHit, WindowFlyout};

/// How a preview arrives and leaves: as a panel, fading out in place, since
/// its thumbnails are gone at once.
const OPEN_TIMING: crate::render::Timing = PANEL.enter;
const CLOSE_TIMING: crate::render::Timing = PANEL.exit;

impl AppState {
    /// Bring up the preview of `key` on `bar`, or a hive's card: rising from
    /// the bar when `rise`, else in place of the one up now. A pin with no
    /// window has no preview: the hover card names it.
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
            let Some(slot) = self.slot_on(bar, key).filter(|slot| !slot.windows.is_empty()) else {
                return;
            };
            let rows = self.picker_rows(bar, &slot);
            let active = self.windows.model.active().map(|entry| entry.bits());
            let mark = active.and_then(|bits| slot.windows.iter().position(|window| *window == bits));
            WindowFlyout::preview(rows, style, mark, self.card_layout(bar), catalog)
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
        // A menu still leaving ends first; a held picker leaving turns back.
        self.settle_exit(SurfaceId::Flyout, (self.flyout.leaving, flyout.kind()), false);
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
        let presence = if rises {
            Presence::ShowFrom {
                offset: slide_offset(self.bar_edge(bar)),
                timing: OPEN_TIMING,
            }
        } else {
            Presence::Rest(1.0)
        };
        let (presence, motion) = if was_up { swap_in(&self.flyout.surface, motion) } else { self.panel_arrival(presence) };
        let arrives = match presence {
            Presence::ShowFrom { timing, .. } => Some(timing.delay + timing.duration),
            _ => None,
        };
        self.flyout.preview.motion = PreviewMotion::opened(arrives.is_some());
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
        self.follow_panels();
        self.flyout.window.show();
        if arrives.is_some() && self.flyout.surface.has_glass() {
            self.flyout.preview.motion = PreviewMotion::stepped();
        } else if let Some(wait) = arrives {
            let _ = self.host.handle().start_interval_timer(FLYOUT_MOTION_TIMER, wait);
        }
    }

    /// The surface opens, or takes other content, as `presence` says: on glass
    /// its thumbnails wait for the step that ends that.
    pub(super) fn hold_thumbnails(&mut self, presence: Presence) {
        if matches!(presence, Presence::ShowFrom { .. }) && panel_glass(&self.settings, &self.glass).is_some() {
            self.flyout.preview.motion = PreviewMotion::stepped();
        }
    }

    /// Show the thumbnails that waited for the surface's arrival, once no
    /// step of it is left: it is over, or its glass went and it stands.
    pub(super) fn release_thumbnails(&mut self) {
        if self.flyout.visible && self.flyout.preview.motion.waits_for_step() && !self.flyout.surface.slide_is_owed() {
            self.flyout.preview.motion.arrive();
            self.sync_thumbnails();
        }
    }

    /// A preview's arrival or fade ended, where the compositor plays it.
    pub(super) fn on_flyout_motion_timer(&mut self) {
        self.host.handle().stop_timer(FLYOUT_MOTION_TIMER);
        if self.flyout.preview.motion.is_closing() {
            self.close_flyout(false);
            return;
        }
        if self.flyout.visible && self.flyout.preview.motion.is_rising() {
            self.flyout.preview.motion.arrive();
            self.sync_thumbnails();
        }
    }

    /// The preview goes: its peek and thumbnails at once, then the panel
    /// fades.
    pub(super) fn close_preview(&mut self) {
        if self.preview_showing().is_none() {
            return;
        }
        self.end_peek();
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
        self.follow_panels();
        if faded.is_err() || armed.is_err() {
            self.close_flyout(false);
        }
    }
}
