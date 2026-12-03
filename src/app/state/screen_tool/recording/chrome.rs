//! A recording's chrome on the desktop: the border's four strips just
//! outside the area, or over its edge where the screen has no room, the
//! countdown's face in its middle while it counts, and the control bar under
//! the area, else over it, else inside it where captures leave it out. All
//! of it is made hidden before the overlay closes; a window that cannot be
//! made, or a bar with nowhere to go, refuses the start. Each window draws
//! on its own, so one that fails never keeps another from drawing: a strip
//! draws when its look changed or its last draw failed, the face each second
//! it counts, the bar each time, sized at its own window's DPI. A strip over
//! the area that captures would hold is never shown, nor waited for. A draw
//! says whether the strips and the bar are all on screen, which the run's
//! start and its recording hang on. A
//! drag by the bar's handle moves it within the screens' work areas, never
//! over the area unless captures leave it out, after which it stays there.
//! Wherever the bar is placed, its place is kept for the recording thread,
//! which leaves a click on it unmarked.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::overlay::virtual_rect;
use super::chrome_strips::{Strip, health_of};
use super::chrome_windows::{ChromeRole, ChromeWindow};
use super::record_clicks::BarSpot;
use super::run::{ChromeHealth, Recorder};
use crate::error::Error;
use crate::locale::Catalog;
use crate::platform::{PhysicalPoint, ScreenRectangle, WindowHandle};
use crate::render::{DpiScale, RenderDevice};
use crate::screen_tools::{RecordFlow, RecordStage, VirtualRect, bar_place, border_strips, centred_in, dragged_place};
use crate::ui::{
    BORDER, FACE_SIDE, RECORD_BAR_MARGIN, RecordBar, RecordBarFace, StripSide, draw_countdown_face, draw_record_strip,
    length_words, record_bar_size, size_words,
};

/// The bar's plate is this far from the border; inside the area, this far
/// from its foot.
const BAR_GAP: f32 = 8.0;
const BAR_INSET: f32 = 16.0;

/// A drag of the bar under way: the pointer and the bar's top-left at the
/// press, and the screens' work areas it stays in.
pub(super) struct BarDrag {
    pub(super) from: PhysicalPoint,
    pub(super) corner: (i32, i32),
    pub(super) works: Vec<VirtualRect>,
}

/// The chrome's windows and where they stand.
pub(super) struct RecordChrome {
    strips: Vec<Strip>,
    face: Option<ChromeWindow>,
    pub(super) bar: ChromeWindow,
    pub(super) painter: RecordBar,
    /// The recorded area and its screen's work area, in physical pixels,
    /// and the screen's DPI.
    area: VirtualRect,
    work: VirtualRect,
    dpi: u32,
    /// Whether captures leave the bar out, so it may go over the area.
    excluded: bool,
    /// The bar's top-left once dragged: it stays there.
    pub(super) dragged: Option<(i32, i32)>,
    pub(super) drag: Option<BarDrag>,
    /// Where the bar stands, kept for the recording thread.
    pub(super) bar_spot: BarSpot,
}

/// Why the chrome could not be made.
#[derive(Debug)]
pub(super) enum ChromeRefusal {
    Window(Error),
    /// The bar fits nowhere it may go.
    NoRoom,
}

impl RecordChrome {
    /// The chrome for `area` on `screen`, whose `work` area and `dpi` it
    /// takes, hidden, with the countdown's face when `counts`; the bar first
    /// shows `shown`.
    pub(super) fn new(
        device: &RenderDevice,
        (area, screen, work, dpi): (VirtualRect, VirtualRect, VirtualRect, u32),
        (counts, shown, catalog): (bool, &RecordBarFace, &Catalog),
    ) -> Result<RecordChrome, ChromeRefusal> {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let sides = [StripSide::Top, StripSide::Bottom, StripSide::Left, StripSide::Right];
        let mut strips = Vec::with_capacity(4);
        for (strip, side) in border_strips(area, border_pixels(dpi), screen).into_iter().zip(sides) {
            let (window, excluded) =
                ChromeWindow::new(device, ChromeRole::Mark, screen_rectangle(strip.rect)).map_err(ChromeRefusal::Window)?;
            strips.push(Strip { window, side, inside: strip.inside, excluded, look: None });
        }
        let face_place = screen_rectangle(centred_in(area, scale.logical_to_physical(FACE_SIDE)));
        let face = match counts {
            true => Some(ChromeWindow::new(device, ChromeRole::Mark, face_place).map_err(ChromeRefusal::Window)?.0),
            false => None,
        };
        let size = bar_pixels(device, shown, catalog, scale);
        let first = ScreenRectangle { left: area.left, top: area.top, right: area.left + size.0, bottom: area.top + size.1 };
        let (bar, excluded) = ChromeWindow::new(device, ChromeRole::Bar, first).map_err(ChromeRefusal::Window)?;
        let painter = RecordBar::default();
        let bar_spot = BarSpot::default();
        let mut chrome = RecordChrome { strips, face, bar, painter, area, work, dpi, excluded, dragged: None, drag: None, bar_spot };
        let placement = chrome.bar_placement(size).ok_or(ChromeRefusal::NoRoom)?;
        chrome.place_bar(placement).map_err(|error| ChromeRefusal::Window(error.into()))?;
        Ok(chrome)
    }

    /// Move the bar to `placement`, and once it is there keep where it
    /// stands, so a click on it makes no ring in the recording.
    pub(super) fn place_bar(&mut self, placement: ScreenRectangle) -> Result<(), crate::render::Error> {
        self.bar.place(placement)?;
        self.bar_spot.set(Some(virtual_rect(placement)));
        Ok(())
    }

    /// Whether `window` is one of its windows.
    pub(super) fn owns(&self, window: WindowHandle) -> bool {
        self.bar.handle == window
            || self.face.as_ref().is_some_and(|face| face.handle == window)
            || self.strips.iter().any(|strip| strip.window.handle == window)
    }

    /// Where the bar dragged to `wanted` may go within `works`: never over
    /// the area and its border unless captures leave it out.
    pub(super) fn dragged_to(&self, wanted: VirtualRect, works: &[VirtualRect]) -> Option<VirtualRect> {
        dragged_place(wanted, (self.area, border_pixels(self.dpi)), works, self.excluded)
    }

    /// Where the bar of `size` pixels goes: where it was dragged, else by the
    /// area. None when it fits nowhere it may go.
    fn bar_placement(&self, (width, height): (i32, i32)) -> Option<ScreenRectangle> {
        if let Some((left, top)) = self.dragged {
            return Some(ScreenRectangle { left, top, right: left + width, bottom: top + height });
        }
        let scale = DpiScale::from_dots_per_inch(self.dpi);
        let gap = scale.logical_to_physical(BAR_GAP - RECORD_BAR_MARGIN);
        let inset = scale.logical_to_physical(BAR_INSET - RECORD_BAR_MARGIN);
        let (placed, _) = bar_place((self.area, self.work), (width, height), (border_pixels(self.dpi), gap, inset), self.excluded)?;
        Some(screen_rectangle(placed))
    }

    /// Hide every window at once.
    pub(super) fn hide(&mut self) {
        self.strips.iter_mut().for_each(|strip| strip.window.hide());
        self.face.iter_mut().for_each(ChromeWindow::hide);
        self.bar.hide();
        self.bar_spot.set(None);
    }

    /// Move every surface onto `device`; each draws anew.
    pub(super) fn rebind(&mut self, device: &RenderDevice) -> Result<(), crate::render::Error> {
        for strip in &mut self.strips {
            strip.look = None;
            strip.window.surface.rebind(device)?;
        }
        self.face.iter_mut().try_for_each(|face| face.surface.rebind(device))?;
        self.bar.surface.rebind(device)
    }

    /// Whether the recorded screen took another scale: its strips, which
    /// stay on it, no longer have the DPI they were made at.
    pub(super) fn rescaled(&self) -> bool {
        self.strips.iter().any(|strip| strip.window.handle.dpi() != strip.window.made_at)
    }

    /// Draw every strip again on the next draw.
    pub(super) fn forget_looks(&mut self) {
        self.strips.iter_mut().for_each(|strip| strip.look = None);
    }
}

/// The border's width at `dpi`, in physical pixels.
fn border_pixels(dpi: u32) -> i32 {
    DpiScale::from_dots_per_inch(dpi).logical_to_physical(BORDER).max(1)
}

/// The bar window's size for `face`, in pixels at `scale`.
fn bar_pixels(device: &RenderDevice, face: &RecordBarFace, catalog: &Catalog, scale: DpiScale) -> (i32, i32) {
    let measure = device.text_core().measure_context();
    let size = record_bar_size(face, catalog, &|text, style| measure.measure_text(text, style).width);
    (scale.logical_to_physical(size.width), scale.logical_to_physical(size.height))
}

/// A desktop rectangle as the platform takes it.
pub(super) fn screen_rectangle(rect: VirtualRect) -> ScreenRectangle {
    ScreenRectangle { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom }
}

/// What the bar shows for `flow` at `now`, the file at `bytes`.
pub(super) fn bar_face(flow: &RecordFlow, bytes: u64, catalog: &Catalog, now: Instant) -> RecordBarFace {
    if flow.confirming() {
        return RecordBarFace::Confirm { armed: flow.armed(now) };
    }
    match flow.stage() {
        RecordStage::Countdown(countdown) => RecordBarFace::Countdown { seconds: countdown.seconds_left(now).max(1) },
        RecordStage::Starting | RecordStage::Ending => RecordBarFace::Starting,
        stage @ (RecordStage::Recording | RecordStage::Paused) => RecordBarFace::Recording {
            time: length_words(flow.shown_time(now).unwrap_or_default()),
            size: size_words(bytes, catalog),
            paused: stage == RecordStage::Paused,
            tracks: flow.tracks(),
            muted: flow.muted(),
        },
    }
}

impl AppState {
    /// Draw the recording's chrome as its flow stands, each window on its
    /// own, and say whether the strips and the bar are all on screen. A
    /// lost render device draws nothing, and none of it is.
    pub(super) fn draw_record_chrome(&mut self) -> ChromeHealth {
        let (palette, style, catalog, now) = (self.settings.palette, self.settings.effective.look.start_style, self.catalog(), Instant::now());
        let instrument = self.settings.instrument_palette;
        let lost = self.render_device_lost;
        let Some(recording) = self.screen_tool.recording.as_mut() else {
            return ChromeHealth::Lost;
        };
        let (flow, bytes, device) = (recording.run.flow, recording.run.recorder.bytes(), &self.render_device);
        let Some(chrome) = recording.chrome.as_mut().filter(|_| !lost) else {
            return ChromeHealth::Lost;
        };
        let paused = flow.stage() == RecordStage::Paused;
        let mut failed = None;
        for strip in chrome.strips.iter_mut().filter(|strip| !strip.withheld()) {
            if strip.look != Some(paused) || !strip.window.on_screen() {
                let side = strip.side;
                match strip.window.draw(device, |context| draw_record_strip(context, &palette, side, paused)) {
                    Ok(()) => strip.look = Some(paused),
                    Err(error) => (strip.look, failed) = (None, Some(error)),
                }
            }
        }
        match (chrome.face.as_mut(), flow.stage()) {
            (Some(face), RecordStage::Countdown(countdown)) => {
                let seconds = countdown.seconds_left(now).max(1);
                if let Err(error) = face.draw(device, |context| draw_countdown_face(context, (&instrument, style), seconds)) {
                    failed = Some(error);
                }
            }
            (Some(face), _) => face.hide(),
            (None, _) => {}
        }
        let face = bar_face(&flow, bytes, catalog, now);
        let size = bar_pixels(device, &face, catalog, DpiScale::from_dots_per_inch(chrome.bar.handle.dpi()));
        let placed = chrome.bar_placement(size).map_or(Ok(()), |placement| chrome.place_bar(placement));
        let painter = &mut chrome.painter;
        let drawn = placed.and_then(|()| chrome.bar.draw(device, |context| painter.draw(context, (&palette, style), &face, catalog)));
        let health = health_of(chrome.strips.iter().map(|strip| (strip.withheld(), strip.window.on_screen())), chrome.bar.on_screen());
        if let Some(error) = drawn.err().or(failed) {
            self.note_render_failure("the recording's chrome failed", &error);
        }
        health
    }

    /// The system asked `window` to draw: whether it is the recording's.
    pub(in crate::app::state) fn redraw_recording(&mut self, window: WindowHandle) -> bool {
        let owned = self.screen_tool.recording.as_ref().is_some_and(|recording| recording.owns(window));
        if owned {
            self.redraw_record_chrome();
        }
        owned
    }

    /// Draw every part of the chrome again, as on a new render device.
    pub(in crate::app::state::screen_tool) fn redraw_record_chrome(&mut self) {
        if let Some(chrome) = self.screen_tool.recording.as_mut().and_then(|recording| recording.chrome.as_mut()) {
            chrome.forget_looks();
        }
        self.record_drawn();
    }
}
