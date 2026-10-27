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
//! once), go with the tray role, and move to a rebuilt render device.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::run_chip::chip_pointer_event;
use super::super::start_lifecycle::toward_bar;
use super::super::status::banner_placement;
use super::super::timers::surface_timers::BALLOON_TIMER;
use super::cell_id;
use super::tray_windows_icons::icon_label;
use crate::error::Error;
use crate::locale::TextKey;
use crate::platform::{
    MouseEvent, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_chip_window, follow_fullscreen,
    message_duration,
};
use crate::render::{Color, DpiScale, MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface};
use crate::tray::{BalloonFate, BannerStack, TrayGesture, balloon_fate};
use crate::ui::motion::CHIP;
use crate::ui::{BalloonBanner, BannerPart};

/// How long after a balloon arrives Hexway looks whether Windows heard of
/// it, and again while its message waits to be sent; how many looks it gets.
const LOOK_AFTER: Duration = Duration::from_secs(1);
const LOOKS: u8 = 4;
/// The banners' gap from the bar and from each other, in DIPs, past the
/// room their windows keep for the shadow.
const GAP: f32 = 8.0;
const SHADOW_ROOM: f32 = 8.0;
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
    entered: bool,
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
    pub(super) windows: Vec<BannerWindow>,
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
            let fullscreen = self.tray_bar().is_some_and(|index| follow_fullscreen(self.bars[index].handle));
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
        let picture = cell.and_then(|cell| cell.picture).map(|picture| (picture, shown.ink));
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

    /// Place every banner at the main bar's end corner, the newest nearest
    /// the bar, and draw it.
    pub(in crate::app::state) fn restack_banners(&mut self) {
        let Some(bar) = self.tray_bar().and_then(|index| self.bars.get(index)) else {
            return;
        };
        let (edge, bounds, dpi) = (bar.spec.edge, bar.handle.screen_bounds(), bar.dpi);
        let work_area = bar.handle.monitor_work_area().unwrap_or(bar.monitor_bounds);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let gap = scale.logical_to_physical(GAP - SHADOW_ROOM);
        let order: Vec<u64> = self.tray.balloons.stack.shown().iter().rev().map(|banner| banner.icon).collect();
        let (device, palette, motion) = (&self.render_device, self.settings.palette, self.motion_scale);
        let entry = Presence::ShowFrom { offset: toward_bar(Some(edge), CHIP.enter_distance()), timing: CHIP.enter };
        let measure = device.text_core().measure_context();
        let mut stacked = 0;
        let mut failed = None;
        for icon in order {
            let Some(shown) = self.tray.balloons.windows.iter_mut().find(|shown| shown.icon == icon) else {
                continue;
            };
            let (width, height) = shown.banner.window_size(&measure);
            let size = (scale.logical_to_physical(width), scale.logical_to_physical(height));
            let placement = banner_placement((edge, bounds, work_area), size, (gap, stacked));
            stacked += size.1 - scale.logical_to_physical(SHADOW_ROOM * 2.0 - GAP);
            shown.handle.move_to(placement);
            let pixels = PhysicalSize { width: size.0.max(1) as u32, height: size.1.max(1) as u32 };
            let banner = &mut shown.banner;
            // A banner showing anew comes in from the bar; one restacked
            // takes its place at once.
            let entering = !std::mem::replace(&mut shown.entered, true);
            let drawn = shown
                .surface
                .resize(pixels, dpi)
                .and_then(|()| if entering { shown.surface.set_presence(entry, motion) } else { Ok(()) })
                .and_then(|()| shown.surface.draw(device, Color::TRANSPARENT, |context| banner.draw(context, &palette)));
            match drawn {
                Ok(()) => shown.window.show(),
                Err(error) => failed = Some(error),
            }
        }
        if let Some(error) = failed {
            self.note_render_failure("balloon banner draw failed", &error);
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
    pub(super) fn close_all_banners(&mut self) {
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
