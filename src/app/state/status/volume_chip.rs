//! The volume by the bar's gestures: the wheel over the status cluster or
//! the media controls moves it 2 a notch, held to 20 up per gesture, and a
//! middle click mutes and unmutes; the media controls' buttons act on
//! Windows' current session. None of it opens a panel or takes the focus.
//! The volume popup shows what a gesture did, 8 DIP off the bar by the
//! volume's glyph, in a click-through window that is never activated; it
//! fades a second after the last notch, and does not show while quick
//! settings shows the slider. A popped-out bar that is hidden ignores the
//! wheel: a change nobody sees is a surprise.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::VOLUME_CHIP_TIMER;
use super::StatusKind;
use super::placement::volume_chip_placement;
use crate::app::status::{GESTURE_PAUSE, SoundCommand, WheelOutcome, gesture_live, middle_click_mute, on_notches};
use crate::error::Error;
use crate::platform::{MediaAction, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_volume_window};
use crate::render::{
    Color, DpiScale, LogicalPoint, LogicalRect, MotionScale, Presence, SurfaceOpacity, Timing, WindowSurface,
};
use crate::ui::motion::{CHIP, HOVER};
use crate::ui::{
    MediaPart, StatusGesture, VOLUME_CHIP_SIZE, VolumeChipContent, VolumeChipPainter, VolumeChipView, VolumeShown,
};

/// How the popup arrives (a fade, where the wheel is) and fades, and how
/// long it stays.
const ARRIVE: Timing = HOVER.enter;
const FADE: Timing = CHIP.exit;
const STAY_MILLISECONDS: u64 = 1000;
/// How far off the bar the popup stands.
const OFF_BAR: f32 = 8.0;

/// The popup's window. Field order is drop order: the surface releases
/// before the window is destroyed.
pub(in crate::app::state) struct VolumeChip {
    handle: WindowHandle,
    surface: WindowSurface,
    shown: bool,
    view: Option<VolumeChipView>,
    /// The bar and the rect, in its DIPs, the popup stands by.
    anchor: Option<(WindowHandle, LogicalRect)>,
    window: Window,
}

impl AppState {
    /// A bar's status element turned the wheel or took a middle click.
    pub(in crate::app::state) fn on_status_gesture(&mut self, bar: WindowHandle, gesture: StatusGesture) {
        let popped_away = self.bar_for(bar).is_some_and(|instance| instance.pop.as_ref().is_some_and(|pop| pop.is_hidden()));
        if popped_away {
            return;
        }
        let shown = self.status.shown.sound.volume;
        let settings = self.settings.effective.quick_settings;
        let anchor = match gesture {
            StatusGesture::Notches { anchor, .. } if settings.wheel => anchor,
            StatusGesture::MiddleClick { anchor } if settings.middle_click => anchor,
            StatusGesture::Notches { .. } | StatusGesture::MiddleClick { .. } => return,
        };
        // An output Hexway cannot read, or one that is not there or refuses,
        // takes nothing and says so; a level not applied is never shown.
        let level = match shown {
            VolumeShown::Unknown => return self.show_volume_chip(bar, anchor, VolumeChipContent::Unknown, false),
            VolumeShown::Level { level, .. } if self.status.shown.sound.settable => level,
            VolumeShown::Level { .. } | VolumeShown::NoOutput => {
                return self.show_volume_chip(bar, anchor, VolumeChipContent::NoOutput, false);
            }
        };
        let (content, capped) = match gesture {
            StatusGesture::Notches { notches, .. } => match self.wheel_volume(notches) {
                Some(outcome) => (VolumeChipContent::Level(outcome.level), outcome.capped),
                None => return,
            },
            StatusGesture::MiddleClick { .. } => match middle_click_mute(shown) {
                Some(muted) => {
                    self.send_sound(SoundCommand::SetMuted(muted));
                    (if muted { VolumeChipContent::Muted } else { VolumeChipContent::Level(level) }, false)
                }
                None => return,
            },
        };
        self.show_volume_chip(bar, anchor, content, capped);
    }

    /// Move the volume by `notches` of the wheel, from the bar or the quick
    /// settings panel alike, under one ear guard: what it asked, or `None`
    /// with no level to move or an output that refuses one.
    pub(super) fn wheel_volume(&mut self, notches: i32) -> Option<WheelOutcome> {
        if !self.status.shown.sound.settable {
            return None;
        }
        let now = self.status.clock();
        let outcome = on_notches(&mut self.status.wheel, now, notches, self.status.shown.sound.volume)?;
        if outcome.unmute {
            self.send_sound(SoundCommand::SetMuted(false));
        }
        self.send_sound(SoundCommand::SetLevel(outcome.level));
        Some(outcome)
    }

    /// A media button on a bar: act on the session its controls show.
    pub(in crate::app::state) fn on_media_button(&mut self, bar: WindowHandle, part: MediaPart) {
        let Some(token) = self.bar_for(bar).and_then(|instance| instance.bar.media_shown()).map(|shown| shown.token) else {
            return;
        };
        let action = match part {
            MediaPart::Previous => MediaAction::Previous,
            MediaPart::Next => MediaAction::Next,
            MediaPart::PlayPause => MediaAction::TogglePlayPause,
            MediaPart::Title => return,
        };
        self.send_media(token, action);
    }

    /// Show the popup by `anchor` on `bar` with `content`.
    fn show_volume_chip(&mut self, bar: WindowHandle, anchor: LogicalRect, content: VolumeChipContent, capped: bool) {
        let quick_settings_open = self.status_flyout.visible
            && self.status_flyout.opened_for.is_some_and(|(_, kind)| kind == StatusKind::QuickSettings);
        if quick_settings_open || self.render_device_lost {
            return;
        }
        if self.status.chip.is_none() {
            match self.make_volume_chip() {
                Ok(chip) => self.status.chip = Some(chip),
                Err(error) => {
                    eprintln!("hexway: the volume popup is unavailable: {error}");
                    return;
                }
            }
        }
        let style = self.settings.effective.look.start_style;
        if let Some(chip) = self.status.chip.as_mut() {
            chip.view = Some(VolumeChipView { content, capped, style });
            chip.anchor = Some((bar, anchor));
        }
        self.draw_volume_chip();
        let wait = if gesture_live(self.status.wheel, self.status.clock()) && capped {
            GESTURE_PAUSE
        } else {
            Duration::from_millis(STAY_MILLISECONDS)
        };
        let _ = self.host.handle().start_interval_timer(VOLUME_CHIP_TIMER, wait);
    }

    /// The snapshot moved while the popup shows a level: it shows the new
    /// one, unless a gesture is under way.
    pub(super) fn refresh_volume_chip(&mut self) {
        let live = gesture_live(self.status.wheel, self.status.clock());
        let level = match self.status.shown.sound.volume {
            VolumeShown::Level { level, muted: false } => level,
            _ => return,
        };
        let Some(chip) = self.status.chip.as_mut().filter(|chip| chip.shown && !live) else {
            return;
        };
        if let Some(view) = chip.view.as_mut().filter(|view| matches!(view.content, VolumeChipContent::Level(_))) {
            view.content = VolumeChipContent::Level(level);
        }
        self.draw_volume_chip();
    }

    /// The gesture ended or the popup has had its time: a capped outline
    /// gives the accent back, then the popup fades, then its window hides.
    pub(in crate::app::state) fn on_volume_chip_timer(&mut self) {
        self.host.handle().stop_timer(VOLUME_CHIP_TIMER);
        let motion = self.motion_scale;
        let Some(chip) = self.status.chip.as_mut() else {
            return;
        };
        let capped = chip.view.as_ref().is_some_and(|view| view.capped);
        if capped {
            if let Some(view) = chip.view.as_mut() {
                view.capped = false;
            }
            self.draw_volume_chip();
            let rest = Duration::from_millis(STAY_MILLISECONDS).saturating_sub(GESTURE_PAUSE);
            let _ = self.host.handle().start_interval_timer(VOLUME_CHIP_TIMER, rest);
            return;
        }
        if !chip.shown {
            chip.window.hide();
            return;
        }
        chip.shown = false;
        let faded = chip.surface.set_presence(Presence::FadeOut(FADE), motion).and_then(|()| chip.surface.commit());
        if faded.is_err() || motion == MotionScale::Off {
            chip.window.hide();
        } else {
            let _ = self.host.handle().start_interval_timer(VOLUME_CHIP_TIMER, FADE.duration);
        }
    }

    /// Let the popup go with the render device it was made on; it is made
    /// again on the next gesture.
    pub(in crate::app::state) fn drop_volume_chip(&mut self) {
        self.host.handle().stop_timer(VOLUME_CHIP_TIMER);
        self.status.chip = None;
    }

    fn make_volume_chip(&self) -> Result<VolumeChip, Error> {
        let placement = ScreenRectangle {
            left: 0,
            top: 0,
            right: 36,
            bottom: 28,
        };
        let window = create_volume_window(placement)?;
        let mut surface = self.render_device.create_window_surface(
            window.handle(),
            PhysicalSize { width: 36, height: 28 },
            96,
            SurfaceOpacity::Translucent,
        )?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        Ok(VolumeChip {
            handle: window.handle(),
            surface,
            shown: false,
            view: None,
            anchor: None,
            window,
        })
    }

    /// Place the popup by its anchor and draw it.
    fn draw_volume_chip(&mut self) {
        let catalog = self.catalog();
        let palette = self.settings.palette;
        let motion = self.motion_scale;
        let measure = self.render_device.text_core().measure_context();
        let Some((bar_window, anchor)) = self.status.chip.as_ref().and_then(|chip| chip.anchor) else {
            return;
        };
        let Some(bar) = self.bars.iter().find(|bar| bar.handle == bar_window) else {
            return;
        };
        let (edge, dpi, bar_bounds) = (bar.spec.edge, bar.dpi, bar.handle.screen_bounds());
        let scale = DpiScale::from_dots_per_inch(dpi);
        let Some(chip) = self.status.chip.as_mut() else {
            return;
        };
        let Some(view) = chip.view else {
            return;
        };
        let width = view.width(catalog, &|text, style| measure.measure_text(text, style).width);
        let size = (scale.logical_to_physical(width), scale.logical_to_physical(VOLUME_CHIP_SIZE.1));
        let anchor_screen = ScreenRectangle {
            left: bar_bounds.left + scale.logical_to_physical(anchor.left),
            top: bar_bounds.top + scale.logical_to_physical(anchor.top),
            right: bar_bounds.left + scale.logical_to_physical(anchor.right),
            bottom: bar_bounds.top + scale.logical_to_physical(anchor.bottom),
        };
        let placed = volume_chip_placement(edge, bar_bounds, anchor_screen, size, scale.logical_to_physical(OFF_BAR));
        chip.handle.move_to(placed);
        let presence = if chip.shown {
            Presence::Rest(1.0)
        } else {
            Presence::ShowFrom {
                offset: LogicalPoint { x: 0.0, y: 0.0 },
                timing: ARRIVE,
            }
        };
        let physical = PhysicalSize {
            width: size.0.max(1) as u32,
            height: size.1.max(1) as u32,
        };
        let mut painter = VolumeChipPainter::new(view, &palette, catalog);
        let drawn = chip
            .surface
            .resize(physical, dpi)
            .and_then(|()| chip.surface.set_presence(presence, motion))
            .and_then(|()| chip.surface.draw_with_layers(&self.render_device, Color::TRANSPARENT, motion, &mut painter));
        match drawn {
            Ok(()) => {
                if !chip.shown {
                    chip.window.show();
                }
                chip.shown = true;
            }
            Err(error) => self.note_render_failure("volume popup draw failed", &error),
        }
    }
}
