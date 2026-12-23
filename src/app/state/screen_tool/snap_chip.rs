//! Hexsnap's chip window: made at the first chip, hidden, and shown at the
//! end of the bar of the screen a capture was taken on (`snap_chip_place`),
//! coming in from the bar as the run chip does.
//! It takes clicks and never the activation, so the focus stays where the
//! capture gave it back. A chip stays 6 s, longer while the pointer is on
//! it, and a newer one replaces it; the capture it is about is kept in
//! memory until it goes, so one not saved can still be saved elsewhere, and
//! so is text read and not copied, so it can still be copied, and the path
//! of a recording it is about. Its thumbnail is a frame of its own on the
//! render device. Its Edit is `snap_chip_edit`.

// -- Std Imports --
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_parts::notice_part;
use super::super::run_chip::chip_pointer_event;
use super::super::start_lifecycle::toward_bar;
use super::super::timers::SNAP_CHIP_TIMER;
use super::snap_chip_place::{screen_now, snap_chip_placement};
use super::snap_delay::DelayEvent;
use super::snap_capture::KeptCapture;
use crate::app::tip_surface::TipSurface;
use crate::error::Error;
use crate::platform::{
    MouseEvent, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_chip_window, enumerate_monitors,
};
use crate::render::{
    Color, DpiScale, LogicalPoint, MotionScale, Presence, RenderContext, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::screen_tools::{RecognizedText, VirtualRect};
use crate::ui::motion::CHIP;
use crate::ui::{CaptureChip, ChipFace, chip_size};

/// The device key of the chip's thumbnail: past every overlay's frame key.
pub(super) const THUMBNAIL_KEY: u64 = u64::MAX;
/// How long a chip stays, how soon a held one is looked at again, and its
/// inset from the work area's corner.
const STAY: Duration = Duration::from_secs(6);
const HELD_LOOK: Duration = Duration::from_secs(1);
const INSET: f32 = 16.0;

/// The chip's window. Field order is drop order: the surface releases before
/// the window is destroyed.
pub(super) struct ChipWindow {
    pub(super) handle: WindowHandle,
    surface: WindowSurface,
    pub(super) chip: CaptureChip,
    shown: bool,
    window: Window,
}

impl ChipWindow {
    fn new(render_device: &RenderDevice) -> Result<ChipWindow, Error> {
        let window = create_chip_window(ScreenRectangle { left: 0, top: 0, right: 64, bottom: 64 })?;
        let size = PhysicalSize { width: 64, height: 64 };
        let mut surface = render_device.create_window_surface(window.handle(), size, 96, SurfaceOpacity::Translucent)?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        Ok(ChipWindow { handle: window.handle(), surface, chip: CaptureChip::default(), shown: false, window })
    }
}

/// Hexsnap's chip: its window once made, what it shows and where.
#[derive(Default)]
pub(super) struct SnapChip {
    pub(super) window: Option<ChipWindow>,
    pub(super) face: Option<ChipFace>,
    /// The screen the chip shows by.
    pub(super) screen: Option<ScreenRectangle>,
    pub(super) kept: Option<KeptCapture>,
    /// A capture whose folder is being chosen, held apart from the chip so a
    /// newer capture or the chip's close neither replaces nor drops it.
    pub(super) choosing: Option<KeptCapture>,
    /// Text read and not copied, which its Copy action copies.
    pub(super) text: Option<RecognizedText>,
    /// The recording it is about, for its Open, Show in folder and Copy file.
    pub(super) video: Option<PathBuf>,
    /// The clipboard's answer to Copy file, once it came.
    pub(super) file_copied: Rc<Cell<Option<bool>>>,
    /// When it goes, unless the pointer is on it or a delay counts.
    leaves: Option<Instant>,
    /// The tip of its History button, made at the first one.
    pub(super) tip: Option<TipSurface>,
}

impl SnapChip {
    /// Whether the chip shows.
    pub(super) fn showing(&self) -> bool {
        self.window.as_ref().is_some_and(|window| window.shown)
    }

    /// Whether `window` is the chip's.
    pub(super) fn owns(&self, window: WindowHandle) -> bool {
        self.window.as_ref().is_some_and(|chip| chip.handle == window)
    }

    /// Move the window onto `device`, when it was made.
    pub(super) fn rebind(&mut self, device: &RenderDevice) -> Result<(), crate::render::Error> {
        self.tip.as_mut().map_or(Ok(()), |tip| tip.rebind(device))?;
        self.window.as_mut().map_or(Ok(()), |chip| chip.surface.rebind(device))
    }
}

impl AppState {
    /// Show `face` on the chip by `screen`, replacing what it showed; it goes
    /// after its stay unless `stays`.
    pub(super) fn show_snap_chip(&mut self, face: ChipFace, screen: ScreenRectangle, stays: bool) {
        self.hide_chip_tip();
        if self.screen_tool.snap_chip.window.is_none() {
            match ChipWindow::new(&self.render_device) {
                Ok(window) => self.screen_tool.snap_chip.window = Some(window),
                Err(error) => return eprintln!("hexway: Hexsnap's chip could not be made: {error}"),
            }
        }
        let thumbnail = self.screen_tool.snap_chip.kept.as_ref().and_then(|kept| kept.thumbnail.as_ref());
        if let Some(Err(error)) = thumbnail.map(|pixels| self.render_device.upload_frame(THUMBNAIL_KEY, pixels)) {
            self.note_render_failure("the chip's thumbnail failed", &error);
        }
        let chip = &mut self.screen_tool.snap_chip;
        (chip.face, chip.screen) = (Some(face), Some(screen));
        chip.leaves = (!stays).then(|| Instant::now() + STAY);
        self.draw_snap_chip();
        self.arm_snap_chip();
    }

    /// Place the chip by its screen's bar, the top one of two, and draw it.
    pub(super) fn draw_snap_chip(&mut self) {
        let (Some(face), Some(wanted)) = (self.screen_tool.snap_chip.face.clone(), self.screen_tool.snap_chip.screen) else {
            return;
        };
        let monitors = enumerate_monitors().unwrap_or_default();
        let screens: Vec<(ScreenRectangle, bool)> = monitors.iter().map(|monitor| (monitor.bounds, monitor.is_primary)).collect();
        let Some(screen) = screen_now(wanted, &screens) else {
            return eprintln!("hexway: no screen is there for Hexsnap's chip");
        };
        let here = self.bars.iter().position(|bar| bar.monitor_bounds == screen && bar.shown);
        // A top bar not on screen yet leaves the chip by the dock.
        let bar = here.and_then(|index| {
            [notice_part(&self.bars, index), index].into_iter().map(|index| &self.bars[index]).find(|bar| bar.shown)
        });
        let stand = bar.map(|bar| (bar.spec.edge, bar.stand()));
        let docked = stand.map(|(edge, stand)| (edge, stand.bounds));
        let monitor = monitors.into_iter().find(|monitor| monitor.bounds == screen);
        let whole = monitor.as_ref().map_or(screen, |monitor| monitor.work_area);
        let work_area = stand.map_or(whole, |(_, stand)| stand.work_area);
        let dpi = monitor.map_or(96, |monitor| monitor.dpi);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let measure = self.render_device.text_core().measure_context();
        let size = chip_size(&measure, &face, scale.physical_to_logical(work_area.width()) - INSET * 2.0);
        let pixels = (scale.logical_to_physical(size.width), scale.logical_to_physical(size.height));
        let placement = snap_chip_placement(docked, work_area, pixels, scale.logical_to_physical(INSET));
        let (palette, style, motion) = (self.settings.palette, self.settings.effective.look.bar_style, self.motion_scale);
        let Some(chip) = self.screen_tool.snap_chip.window.as_mut() else {
            return;
        };
        chip.handle.move_to(placement);
        let physical = PhysicalSize { width: pixels.0.max(1) as u32, height: pixels.1.max(1) as u32 };
        let mut thumbnail = |context: &mut RenderContext<'_>, region: VirtualRect, origin: LogicalPoint, magnification: u32| {
            let source = ScreenRectangle { left: region.left, top: region.top, right: region.right, bottom: region.bottom };
            context.draw_image_region(THUMBNAIL_KEY, source, origin, magnification).map(|_| ())
        };
        let painter = &mut chip.chip;
        // A chip showing anew comes in from the bar, as the run chip does.
        let entry = Presence::ShowFrom { offset: toward_bar(docked.map(|(edge, _)| edge), CHIP.enter_distance()), timing: CHIP.enter };
        let entering = !chip.shown;
        let drawn = chip.surface.resize(physical, dpi).and_then(|()| if entering { chip.surface.set_presence(entry, motion) } else { Ok(()) }).and_then(|()| {
            chip.surface.draw(&self.render_device, Color::TRANSPARENT, |context| {
                painter.draw(context, (&palette, style), &face, &mut thumbnail)
            })
        });
        match drawn {
            Ok(()) if !chip.shown => {
                chip.window.show();
                chip.shown = true;
            }
            Ok(()) => {}
            Err(error) => self.note_render_failure("Hexsnap's chip failed", &error),
        }
    }

    /// The chip goes at once, with what it kept.
    pub(super) fn hide_snap_chip(&mut self) {
        let chip = &mut self.screen_tool.snap_chip;
        (chip.face, chip.kept, chip.text, chip.leaves, chip.video) = (None, None, None, None, None);
        if let Some(window) = chip.window.as_mut().filter(|window| window.shown) {
            window.window.hide();
            window.shown = false;
            window.chip.let_go();
        }
        self.hide_chip_tip();
        self.render_device.release_frame(THUMBNAIL_KEY);
        self.host.handle().stop_timer(SNAP_CHIP_TIMER);
    }

    /// A pointer event on the chip: hover, press, and what a click chose.
    pub(super) fn on_snap_chip_mouse(&mut self, event: MouseEvent) {
        let Some(chip) = self.screen_tool.snap_chip.window.as_mut() else {
            return;
        };
        let Some(event) = chip_pointer_event(&chip.surface, event) else {
            return;
        };
        let (redraw, chosen) = chip.chip.on_pointer(event);
        if !chip.chip.hovered() && self.screen_tool.snap_chip.leaves.is_some() {
            self.screen_tool.snap_chip.leaves = Some(Instant::now() + STAY);
            self.arm_snap_chip();
        }
        self.follow_chip_tip();
        match chosen {
            Some(action) => self.on_snap_chip_action(action),
            None if redraw => self.draw_snap_chip(),
            None => {}
        }
    }

    /// The chip's timer: a delay's next second, or the end of its stay,
    /// which waits while the pointer is on it.
    pub(in crate::app::state) fn on_snap_chip_timer(&mut self) {
        if self.screen_tool.snap_delay.is_some() {
            return self.on_delay(DelayEvent::Tick(Instant::now()));
        }
        // A folder being chosen from it keeps it, and the capture it holds.
        let hovered = self.screen_tool.snap_chip.window.as_ref().is_some_and(|chip| chip.chip.hovered())
            || self.runs.dialog_open.get();
        let now = Instant::now();
        match self.screen_tool.snap_chip.leaves {
            Some(leaves) if now >= leaves && !hovered => self.hide_snap_chip(),
            Some(leaves) => {
                // Held: look again in a moment rather than at once.
                self.screen_tool.snap_chip.leaves = Some(leaves.max(now + HELD_LOOK));
                self.arm_snap_chip();
            }
            None => self.host.handle().stop_timer(SNAP_CHIP_TIMER),
        }
    }

    /// Wake at the end of the chip's stay, or a second on while the pointer
    /// holds it.
    fn arm_snap_chip(&mut self) {
        let Some(leaves) = self.screen_tool.snap_chip.leaves else {
            return;
        };
        let wait = leaves.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
        if self.host.handle().start_interval_timer(SNAP_CHIP_TIMER, wait).is_err() {
            eprintln!("hexway: Hexsnap's chip has no timer, so it goes now");
            self.hide_snap_chip();
        }
    }

    /// Keep the chip up for `stay` rather than the usual stay.
    pub(super) fn hold_snap_chip_for(&mut self, stay: Duration) {
        if self.screen_tool.snap_chip.leaves.is_some() {
            self.screen_tool.snap_chip.leaves = Some(Instant::now() + stay);
            self.arm_snap_chip();
        }
    }

    /// The chip's window, which a folder chosen from it is asked over.
    pub(in crate::app::state) fn snap_chip_window(&self) -> Option<WindowHandle> {
        self.screen_tool.snap_chip.window.as_ref().map(|chip| chip.handle)
    }

    /// Draw the chip again where it is, as asked by the system.
    pub(super) fn redraw_snap_chip(&mut self) {
        if !self.render_device_lost {
            self.draw_snap_chip();
        }
    }

    /// The device was rebuilt: the thumbnail goes on it again.
    pub(super) fn restore_snap_chip_thumbnail(&mut self) {
        let thumbnail = self.screen_tool.snap_chip.kept.as_ref().and_then(|kept| kept.thumbnail.as_ref());
        if let Some(Err(error)) = thumbnail.map(|pixels| self.render_device.upload_frame(THUMBNAIL_KEY, pixels)) {
            self.note_render_failure("the chip's thumbnail could not be restored", &error);
        }
    }
}
