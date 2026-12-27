//! The window of the update's card and of the line after an update: made at
//! the first one, hidden, and shown at the end of the main bar where
//! Hexsnap's chip goes (`snap_chip_placement`), coming in from the bar as the
//! run chip does. It takes clicks and never the activation, and is drawn
//! again only when what it shows or where it stands changed. Its title says
//! what it is about, for a screen reader. The window with the notes opens and
//! closes here too, as the state says.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_parts::notice_part;
use super::super::chip_place::overlaps;
use super::super::run_chip::chip_pointer_event;
use super::super::screen_tool::snap_chip_place::snap_chip_placement;
use super::super::start_lifecycle::toward_bar;
use super::gate::{DeskFacts, came_by_itself, may_show};
use super::today;
use crate::config::DockEdge;
use crate::error::Error;
use crate::platform::{
    MouseEvent, PhysicalSize, ScreenRectangle, Window, WindowHandle, create_chip_window, enumerate_monitors,
    exclusive_fullscreen_front, fullscreen_app_front, session_locked,
};
use crate::render::{
    Color, DpiScale, Error as RenderError, LogicalSize, MotionScale, Presence, RenderDevice, SurfaceOpacity, WindowSurface,
};
use crate::ui::motion::CHIP;
use crate::ui::{
    CardFace, UPDATE_CARD_SIZE, UpdateCard, UpdateLine, card_face, details_face, line_words, update_line_size,
};

/// Its inset from the work area's corner.
const INSET: f32 = 16.0;

/// What the window shows.
#[derive(Clone, Debug, PartialEq)]
enum Shown {
    Card(CardFace),
    Line(String),
}

/// Where the window stands: its place, its screen's scale, and the edge of
/// the bar it comes in from.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    place: ScreenRectangle,
    dpi: u32,
    edge: Option<DockEdge>,
}

/// The window. Field order is drop order: the surface releases before the
/// window is destroyed.
pub(super) struct CardWindow {
    pub(super) handle: WindowHandle,
    surface: WindowSurface,
    card: UpdateCard,
    line: UpdateLine,
    /// What was last drawn, and where, while it is on screen.
    shown: Option<(Shown, Spot)>,
    window: Window,
}

impl CardWindow {
    fn new(render_device: &RenderDevice) -> Result<CardWindow, Error> {
        let window = create_chip_window(ScreenRectangle { left: 0, top: 0, right: 64, bottom: 64 })?;
        let size = PhysicalSize { width: 64, height: 64 };
        let mut surface = render_device.create_window_surface(window.handle(), size, 96, SurfaceOpacity::Translucent)?;
        surface.set_presence(Presence::Hidden, MotionScale::Off)?;
        let (card, line) = Default::default();
        Ok(CardWindow { handle: window.handle(), surface, card, line, shown: None, window })
    }

    /// Whether the pointer is on it, which keeps what it says up.
    pub(super) fn hovered(&self) -> bool {
        self.card.hovered() || self.line.hovered()
    }

    fn hide(&mut self) {
        if self.shown.take().is_some() {
            self.window.hide();
            self.card.let_go();
            self.line.let_go();
        }
    }
}

impl AppState {
    /// Show the card or the line the state asks for, where it may show, and
    /// tell the state what is on screen: its countdown runs only then.
    pub(super) fn follow_update_card(&mut self) {
        let now = Instant::now();
        let catalog = self.catalog();
        let Some(state) = &self.update.state else {
            return;
        };
        let card = state.card(now);
        let face = card.and_then(|card| card_face(state, card, catalog)).map(Shown::Card);
        let shown = face.or_else(|| state.line().then(|| Shown::Line(line_words(state.running(), catalog))));
        let unasked = card.is_none_or(came_by_itself);
        let seen = match shown {
            Some(shown) => match self.update_spot(&shown) {
                Some(spot) if may_show(self.update_desk(spot), unasked) => self.show_update_card(shown, spot, false),
                _ => None,
            },
            None => None,
        };
        if seen.is_none()
            && let Some(window) = self.update.window.as_mut()
        {
            window.hide();
        }
        if let Some(state) = self.update.state.as_mut() {
            state.card_seen(seen == Some(true), now);
            state.line_seen(seen == Some(false), now);
        }
    }

    /// Where the window goes to show `shown`: by the main screen's bar, the
    /// top one of two, as Hexsnap's chip does.
    fn update_spot(&self, shown: &Shown) -> Option<Spot> {
        let main = self.bars.iter().position(|bar| bar.spec.is_main);
        let bar = main.and_then(|index| {
            [notice_part(&self.bars, index), index].into_iter().map(|index| &self.bars[index]).find(|bar| bar.shown)
        });
        let (docked, work_area, dpi) = match bar {
            Some(bar) => {
                let stand = bar.stand();
                (Some((bar.spec.edge, stand.bounds)), stand.work_area, bar.dpi)
            }
            None => {
                let monitor = enumerate_monitors().ok()?.into_iter().find(|monitor| monitor.is_primary)?;
                (None, monitor.work_area, monitor.dpi)
            }
        };
        let scale = DpiScale::from_dots_per_inch(dpi);
        let LogicalSize { width, height } = match shown {
            Shown::Card(_) => UPDATE_CARD_SIZE,
            Shown::Line(words) => {
                update_line_size(&self.render_device.text_core().measure_context(), words, self.catalog())
            }
        };
        let pixels = (scale.logical_to_physical(width), scale.logical_to_physical(height));
        let place = snap_chip_placement(docked, work_area, pixels, scale.logical_to_physical(INSET));
        Some(Spot { place, dpi, edge: docked.map(|(edge, _)| edge) })
    }

    /// What the desk has against a card at `spot` now.
    fn update_desk(&self, spot: Spot) -> DeskFacts {
        let on_covered_bar = self.bars.iter().any(|bar| bar.spec.is_main && self.runs.chip.covered.contains(&bar.handle));
        let quiet = &self.status.quiet;
        DeskFacts {
            fullscreen: on_covered_bar || fullscreen_app_front() || exclusive_fullscreen_front(),
            quiet: quiet.calm.is_on() || quiet.presenting,
            screen_tool: self.screen_tool.holds_bars(),
            other_card: self.notice_stands()
                || self.screen_tool.chip_stands()
                || self.runs.chip.bounds().is_some_and(|chip| overlaps(chip, spot.place)),
            device_lost: self.render_device_lost,
            displays_settling: self.topology_settling,
            locked: session_locked() == Some(true),
            quitting: self.screen_tool.quitting(),
        }
    }

    /// Show `shown` at `spot`, drawn again when it changed or `again` asks;
    /// `Some(true)` for the card, `Some(false)` for the line, `None` when it
    /// is not on screen.
    fn show_update_card(&mut self, shown: Shown, spot: Spot, again: bool) -> Option<bool> {
        if self.update.window.is_none() {
            match CardWindow::new(&self.render_device) {
                Ok(window) => self.update.window = Some(window),
                Err(error) => {
                    eprintln!("hexway: the update's card could not be made: {error}");
                    return None;
                }
            }
        }
        let is_card = matches!(shown, Shown::Card(_));
        let next = (shown, spot);
        let (palette, style, motion) = (self.settings.palette, self.settings.effective.look.bar_style, self.motion_scale);
        let catalog = self.catalog();
        let window = self.update.window.as_mut()?;
        if !again && window.shown.as_ref() == Some(&next) {
            return Some(is_card);
        }
        let entering = window.shown.is_none();
        let title = match &next.0 {
            Shown::Card(face) => &face.title,
            Shown::Line(words) => words,
        };
        window.handle.set_title(title);
        window.handle.move_to(spot.place);
        let physical = PhysicalSize { width: spot.place.width().max(1) as u32, height: spot.place.height().max(1) as u32 };
        let entry = Presence::ShowFrom { offset: toward_bar(spot.edge, CHIP.enter_distance()), timing: CHIP.enter };
        let (card, line, look) = (&mut window.card, &mut window.line, (&palette, style));
        let drawn = window
            .surface
            .resize(physical, spot.dpi)
            .and_then(|()| if entering { window.surface.set_presence(entry, motion) } else { Ok(()) })
            .and_then(|()| {
                window.surface.draw(&self.render_device, Color::TRANSPARENT, |context| match &next.0 {
                    Shown::Card(face) => card.draw(context, look, face),
                    Shown::Line(words) => line.draw(context, look, words, catalog),
                })
            });
        if let Err(error) = drawn {
            self.note_render_failure("the update's card failed", &error);
            return None;
        }
        if entering {
            window.window.show();
        }
        window.shown = Some(next);
        Some(is_card)
    }

    /// Draw the window again as it is, with the colours and words of now.
    pub(in crate::app::state) fn redraw_update_card(&mut self) {
        let last = self.update.window.as_ref().and_then(|window| window.shown.clone());
        if let Some((shown, spot)) = last.filter(|_| !self.render_device_lost) {
            self.show_update_card(shown, spot, true);
        }
    }

    /// A paint asked of the window, if `window` is it. Returns whether it was.
    pub(in crate::app::state) fn redraw_update_window(&mut self, window: WindowHandle) -> bool {
        let owns = self.owns_update_card(window);
        if owns {
            self.redraw_update_card();
        }
        owns
    }

    /// The window goes while a screen tool's session runs, and comes back
    /// after it if it still has something to say.
    pub(in crate::app::state) fn show_update_window(&mut self, shown: bool) {
        if shown {
            return self.follow_update();
        }
        if let Some(window) = self.update.window.as_mut() {
            window.hide();
        }
        if let Some(state) = self.update.state.as_mut() {
            state.card_seen(false, Instant::now());
            state.line_seen(false, Instant::now());
        }
    }

    /// Move the window onto `device`, when it was made.
    pub(in crate::app::state) fn rebind_update_card(&mut self, device: &RenderDevice) -> Result<(), RenderError> {
        self.update.window.as_mut().map_or(Ok(()), |window| window.surface.rebind(device))
    }

    /// A pointer event on the window, if `window` is it. Returns whether it
    /// was.
    pub(in crate::app::state) fn on_update_mouse(&mut self, window: WindowHandle, event: MouseEvent) -> bool {
        let Some(card) = self.update.window.as_mut().filter(|card| card.handle == window) else {
            return false;
        };
        let Some(event) = chip_pointer_event(&card.surface, event) else {
            return true;
        };
        let (redraw, chosen) = match card.shown {
            Some((Shown::Card(_), _)) => card.card.on_pointer(event),
            Some((Shown::Line(_), _)) => card.line.on_pointer(event),
            None => (false, None),
        };
        if redraw {
            self.redraw_update_card();
        }
        if let Some(act) = chosen {
            self.act_on_update_card(act);
        }
        true
    }

    /// Open, fill or close the window with the notes, as the state says.
    pub(super) fn follow_update_details(&mut self) {
        let catalog = self.catalog();
        let shown = self.update.state.as_ref().and_then(|state| state.details());
        match shown.zip(today()) {
            Some((shown, today)) => {
                let face = details_face(shown, today, catalog);
                self.show_update_details(face);
            }
            None => self.drop_update_details(),
        }
    }
}
