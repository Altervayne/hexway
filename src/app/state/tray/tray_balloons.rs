//! Hexway's own banners for apps' balloons, the fallback while passing the
//! tray's messages on to Explorer is down. A balloon an app shows is passed
//! on with everything else, and Windows makes it its own notification; a
//! second after it arrives, and each second after that while it waits to be
//! sent, Hexway looks whether the balloon's own message reached Explorer's
//! tray, and only when it did not, or never left by the last look, shows the
//! balloon itself, at the main bar's end corner, unless Quiet mode, Focus or
//! a fullscreen window holds it. The app hears its banner shown, clicked
//! (with the foreground) or timed out, as Explorer would tell it; answering
//! a banner clears its icon's unread dot. Banners never take the focus, come
//! in from the bar and fade out in place before they go (the rest restack at
//! once), go with the tray role, and move to a rebuilt render device. Where
//! the banners stack is `banner_restack`'s.

// Submodules.
mod banner_restack;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::run_chip::chip_pointer_event;
use super::super::timers::surface_timers::BALLOON_TIMER;
use super::cell_id;
use super::tray_pictures::tray_ink;
use super::tray_windows_icons::icon_label;
use crate::error::Error;
use crate::locale::TextKey;
use crate::platform::{
    MouseEvent, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_chip_window, follow_fullscreen,
    message_duration,
};
use crate::render::{MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::tray::{BalloonFate, BannerStack, TrayGesture, balloon_fate};
use crate::ui::{BalloonBanner, BannerPart};

/// How long after a balloon arrives Hexway looks whether Windows heard of
/// it, and again while its message waits to be sent; how many looks it gets.
const LOOK_AFTER: Duration = Duration::from_secs(1);
const LOOKS: u8 = 4;
/// The word beside the app's name.
const NOW: TextKey = TextKey::new("tray.balloon_now");

/// One banner's window. Field order is drop order: the surface releases
/// before its window is destroyed.
pub(in crate::app::state) struct BannerWindow {
    pub(in crate::app::state) handle: WindowHandle,
    pub(in crate::app::state) surface: WindowSurface,
    pub(super) banner: BalloonBanner,
    icon: u64,
    /// It came in with its first frame.
    pub(in crate::app::state) entered: bool,
    window: Window,
}

/// What the UI keeps of the banners.
#[derive(Default)]
pub(in crate::app::state) struct BalloonSide {
    /// The newest balloon taken in.
    taken: u64,
    /// Balloons waiting to learn whether Windows heard of them, as their
    /// icon, serial and looks so far, and when to look.
    waiting: Vec<(u64, u64, u8)>,
    look_at: Option<Instant>,
    /// Balloons whose banner the person answered: their dot goes.
    answered: Vec<u64>,
    stack: BannerStack,
    pub(in crate::app::state) windows: Vec<BannerWindow>,
    origin: Option<Instant>,
}

impl BalloonSide {
    fn now(&mut self) -> Duration {
        self.origin.get_or_insert_with(Instant::now).elapsed()
    }

    /// The balloons whose banner the person answered.
    pub(super) fn answered(&self) -> &[u64] {
        &self.answered
    }
}

impl AppState {
    /// A hand-over brought balloons Hexway has not taken yet: Hexway looks a
    /// second later whether Windows heard of them. A banner whose icon left
    /// goes.
    pub(super) fn follow_balloons(&mut self) {
        let side = &mut self.tray.balloons;
        let fresh: Vec<(u64, u64)> = self
            .tray
            .live
            .icons
            .iter()
            .filter_map(|icon| Some((cell_id(icon.key), icon.balloon.as_ref()?.serial)))
            .filter(|(_, serial)| *serial > side.taken)
            .collect();
        side.taken = fresh.iter().map(|(_, serial)| *serial).max().unwrap_or(0).max(side.taken);
        if !fresh.is_empty() {
            side.waiting.extend(fresh.into_iter().map(|(icon, serial)| (icon, serial, 0)));
            side.look_at = Some(Instant::now() + LOOK_AFTER);
        }
        let serials: Vec<u64> = self.tray.live.icons.iter().filter_map(|icon| Some(icon.balloon.as_ref()?.serial)).collect();
        self.tray.balloons.answered.retain(|serial| serials.contains(serial));
        let live: Vec<u64> = self.tray.live.icons.iter().map(|icon| cell_id(icon.key)).collect();
        let gone: Vec<u64> = self.tray.balloons.windows.iter().map(|shown| shown.icon).filter(|icon| !live.contains(icon)).collect();
        for icon in gone {
            self.tray.balloons.stack.take(icon);
            self.close_banner(icon);
        }
        self.arm_balloon_timer();
    }

    /// The balloon timer fired: the waiting balloons learn their fate, and
    /// banners whose time ran out go.
    pub(in crate::app::state) fn on_balloon_timer(&mut self) {
        self.host.handle().stop_timer(BALLOON_TIMER);
        let due = self.tray.balloons.look_at.is_some_and(|at| at <= Instant::now());
        if due {
            self.tray.balloons.look_at = None;
            let waiting = std::mem::take(&mut self.tray.balloons.waiting);
            let fullscreen = self.tray_bar().is_some_and(|index| follow_fullscreen(self.bars[index].handle, false));
            let held = self.status.quiet.calm.is_on() || fullscreen;
            for (icon, serial, looks) in waiting {
                let Some(landed) = self.tray.role.host().map(|host| host.balloon_landed(serial)) else {
                    continue;
                };
                match balloon_fate(landed, looks + 1 >= LOOKS, held) {
                    BalloonFate::Wait => self.tray.balloons.waiting.push((icon, serial, looks + 1)),
                    BalloonFate::Banner => self.show_banner((icon, serial)),
                    BalloonFate::Windows | BalloonFate::Held => {}
                }
            }
            if !self.tray.balloons.waiting.is_empty() {
                self.tray.balloons.look_at = Some(Instant::now() + LOOK_AFTER);
            }
        }
        let now = self.tray.balloons.now();
        for (icon, _) in self.tray.balloons.stack.expire(now) {
            self.close_banner(icon);
            self.deliver_tray_at_pointer(icon, TrayGesture::BalloonTimedOut);
        }
        self.restack_banners();
        self.arm_balloon_timer();
    }

    /// Run the balloon timer until the next look or the next banner's end.
    fn arm_balloon_timer(&mut self) {
        let host = self.host.handle();
        let started = self.tray.balloons.origin;
        let look = self.tray.balloons.look_at.map(|at| at.saturating_duration_since(Instant::now()));
        let end = self.tray.balloons.stack.next_end().zip(started).map(|(end, origin)| end.saturating_sub(origin.elapsed()));
        match look.into_iter().chain(end).min() {
            Some(wait) => {
                let _ = host.start_interval_timer(BALLOON_TIMER, wait + Duration::from_millis(16));
            }
            None => host.stop_timer(BALLOON_TIMER),
        }
    }

    /// Show `icon`'s balloon `serial` on a banner of its own; a banner sent
    /// away for room tells its app it timed out.
    fn show_banner(&mut self, (icon, serial): (u64, u64)) {
        let Some(live) = self.tray.live.icons.iter().find(|live| cell_id(live.key) == icon) else {
            return;
        };
        let Some(note) = live.balloon.as_ref().filter(|note| note.serial == serial) else {
            return;
        };
        let words = (icon_label(live.key, &live.tip, self.catalog()), note.title.as_str().to_owned(), note.text.as_str().to_owned(), self.catalog().text(NOW).to_owned());
        let flags = note.flags;
        let (shown, _, _) = self.tray_shown();
        let cell = shown.on_bar.iter().chain(&shown.hidden).find(|cell| cell.id == icon);
        let dpi = self.tray_bar().map_or(96, |index| self.bars[index].dpi);
        let picture = cell.and_then(|cell| cell.picture).map(|picture| (picture, tray_ink(&self.settings.palette)));
        let banner = BalloonBanner::new(words, flags, picture, self.settings.effective.look.start_style);
        let now = self.tray.balloons.now();
        let gone = self.tray.balloons.stack.push((icon, serial), now, message_duration());
        if let Some((gone, _)) = gone {
            self.close_banner(gone);
            self.deliver_tray_at_pointer(gone, TrayGesture::BalloonTimedOut);
        }
        self.close_banner(icon);
        match make_banner_window(&self.render_device, banner, icon, dpi) {
            Ok(window) => {
                self.tray.balloons.windows.push(window);
                self.deliver_tray_at_pointer(icon, TrayGesture::BalloonShown);
            }
            Err(error) => {
                self.tray.balloons.stack.take(icon);
                eprintln!("hexway: a tray icon's balloon could not show: {error}");
            }
        }
    }

    /// A pointer event reached a window that may be a banner. Returns
    /// whether it was one.
    pub(in crate::app::state) fn on_banner_mouse(&mut self, window: WindowHandle, event: MouseEvent) -> bool {
        let Some(shown) = self.tray.balloons.windows.iter_mut().find(|shown| shown.handle == window) else {
            return false;
        };
        let Some(event) = chip_pointer_event(&shown.surface, event) else {
            return true;
        };
        let was_hovered = shown.banner.hovered();
        let (redraw, chosen) = shown.banner.on_pointer(event);
        let (icon, hovered) = (shown.icon, shown.banner.hovered());
        if let Some(part) = chosen {
            if let Some((_, serial)) = self.tray.balloons.stack.take(icon) {
                self.tray.balloons.answered.push(serial);
            }
            self.close_banner(icon);
            let gesture = if part == BannerPart::Body { TrayGesture::BalloonClicked } else { TrayGesture::BalloonTimedOut };
            self.deliver_tray_at_pointer(icon, gesture);
            self.refresh_tray();
        } else if hovered != was_hovered {
            let now = self.tray.balloons.now();
            self.tray.balloons.stack.hover(hovered.then_some(icon), now, message_duration());
        }
        if redraw || chosen.is_some() {
            self.restack_banners();
        }
        self.arm_balloon_timer();
        true
    }

    /// Take `icon`'s banner window away: it fades out in place, then goes.
    fn close_banner(&mut self, icon: u64) {
        let windows = &mut self.tray.balloons.windows;
        let gone = windows.iter().position(|shown| shown.icon == icon).map(|index| windows.remove(index));
        self.let_banner_go(gone);
    }

    /// Every banner goes, the tray with them, each fading out in place.
    pub(in crate::app::state) fn close_all_banners(&mut self) {
        let side = std::mem::take(&mut self.tray.balloons);
        side.windows.into_iter().for_each(|banner| self.let_banner_go(Some(banner)));
        self.host.handle().stop_timer(BALLOON_TIMER);
    }

    /// Move every banner onto `device`.
    pub(in crate::app::state) fn rebind_banners(&mut self, device: &RenderDevice) -> Result<(), crate::render::Error> {
        self.tray.balloons.windows.iter_mut().try_for_each(|shown| shown.surface.rebind(device))
    }
}

/// A hidden banner window with its surface, showing with its first frame.
fn make_banner_window(device: &RenderDevice, banner: BalloonBanner, icon: u64, dpi: u32) -> Result<BannerWindow, Error> {
    let window = create_chip_window(ScreenRectangle { left: 0, top: 0, right: 64, bottom: 64 })?;
    let mut surface = device.create_window_surface(window.handle(), PhysicalSize { width: 64, height: 64 }, dpi, SurfaceOpacity::Translucent)?;
    surface.set_presence(Presence::Hidden, MotionScale::Off)?;
    Ok(BannerWindow { handle: window.handle(), surface, banner, icon, entered: false, window })
}
