//! Hexsnap's overlay on one screen. The base is the screen's frozen frame,
//! one to one and opaque from the first frame, with the quiet mark round it
//! and the dim over everything a capture would leave out. What it would take
//! is marked over it: a lit window, element or screen in the accent
//! outline, a drawn area with its snapped sides and the guides along the
//! edges they caught, a held area's handles, a dropped corner's pin, and the
//! plate naming it all. The loupe sits beside the pointer when it is on. On
//! the screen under the pointer the bar, its hint and the Delay menu ride a
//! layer above, which fades in with the session's first frame and hides
//! while a drag is under way. On a held area the pre-record bar and its
//! countdown menu take the bar's place, with what it notes about the area
//! on a plate of its own under the keys.

// -- Crate Imports --
use super::mode_bar::{BarWords, MODES_PART, bar_parts};
use super::pre_record_bar::{COUNTDOWN_PART, HeldFacts, PreRecordWords, pre_record_parts};
use super::snap_readout::{draw_snap_readout, readout_words};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalRect, RenderContext};
use crate::screen_tools::{Axis, Catch, SnapSide, SnapTool, Taken, VirtualPoint, VirtualRect, is_empty};
use crate::ui::copy::HINT_ALL_KEYS;
use crate::ui::instruments::bar_menu::{draw_bar_menu, place_bar_menu};
use crate::ui::instruments::bar_state::{BarControl, BarPhase, BarPlaced, BarState};
use crate::ui::instruments::dim::draw_dim;
use crate::ui::instruments::frame_space::{FrameDrawer, FrameSpace};
use crate::ui::instruments::guides::{Guide, draw_guide};
use crate::ui::instruments::hint_items::{HintFor, hint_items};
use crate::ui::instruments::hint_list::{BarHint, draw_note, place_note};
use crate::ui::instruments::instrument_bar::{BarPart, InstrumentBar, draw_bar, place_bar};
use crate::ui::instruments::loupe::{LoupeKit, LoupeShown, draw_loupe};
use crate::ui::instruments::screen_mark::draw_screen_mark;
use crate::ui::instruments::selection::{Edge, draw_drawn, draw_handles, draw_lit, draw_pin};

/// The bar's layer, its gap under the top of the work area, the room the
/// screen leaves either side of it, and the Delay button's place on the bar.
const BAR_LAYER: LayerKey = LayerKey(1);
const BAR_TOP_GAP: f32 = 16.0;
const BAR_MARGIN: f32 = 16.0;
const DELAY_PART: usize = 4;

/// What one overlay shows this frame.
#[derive(Clone, Copy)]
pub struct CaptureScreen<'a> {
    /// This screen on the desktop, in its pixels, and every screen's.
    pub bounds: VirtualRect,
    pub screens: &'a [VirtualRect],
    pub tool: &'a SnapTool,
    /// The windows' titles at the freeze, by their place.
    pub titles: &'a [String],
    /// Whether the loupe is on, which the bar's toggle shows.
    pub loupe_on: bool,
    /// The loupe, on the screen the pointer is on.
    pub loupe: Option<LoupeShown<'a>>,
    /// The screen's work area, while the bar shows on this screen.
    pub work_area: Option<VirtualRect>,
    pub phase: BarPhase,
    /// Ctrl is held: the hint says snapping is off.
    pub control: bool,
    /// What the pre-record bar shows about a held area.
    pub held: Option<HeldFacts<'a>>,
}

/// Paints one overlay: its base, and the bar's layer on the screen under the
/// pointer.
pub struct CapturePainter<'a> {
    pub bar: &'a mut BarState,
    pub screen: CaptureScreen<'a>,
    pub palette: &'a Palette,
    pub style: BarStyle,
    pub catalog: &'static Catalog,
    /// Draws the frozen frame, one to one, over the whole overlay, and the
    /// loupe's part of it magnified.
    pub frame: FrameDrawer<'a>,
}

impl<'a> CapturePainter<'a> {
    /// Run `body` with the bar as the tool stands, its words and the menu's,
    /// fitted to the work area's room.
    fn with_bar<Answer>(
        &self,
        context: &mut RenderContext<'_>,
        body: impl FnOnce(&mut RenderContext<'_>, &InstrumentBar<'_>, &BarWords<'_>) -> Answer,
    ) -> Answer {
        let tool = self.screen.tool;
        let words = BarWords::new(tool, self.catalog);
        let mut modes = Vec::new();
        let scale = context.dpi_scale();
        let room = self.screen.work_area.map_or(f32::MAX, |work| {
            scale.physical_to_logical(work.right - work.left) - BAR_MARGIN * 2.0
        });
        let parts = bar_parts(context, (tool, &words, &mut modes), (self.screen.loupe_on, room));
        let items = hint_items(HintFor::Snap { stage: tool.stage(), control: self.screen.control }, self.catalog);
        let hint = BarHint::Keys { items: &items, link: self.bar.link_words(self.catalog.text(HINT_ALL_KEYS)) };
        let bar = InstrumentBar { parts: &parts, hint, hovered: self.bar.hovered, pressed: self.bar.pressed };
        body(context, &bar, &words)
    }

    /// What the pre-record bar notes about the held area.
    fn held_facts(&self) -> HeldFacts<'a> {
        self.screen.held.unwrap_or(HeldFacts { size: (0, 0), note: None, record_off: true })
    }

    /// Run `body` with the pre-record bar as the held area stands, its
    /// words and the countdown menu's; its hint is the area's keys.
    fn with_pre_record_bar<Answer>(
        &self,
        context: &mut RenderContext<'_>,
        body: impl FnOnce(&mut RenderContext<'_>, &InstrumentBar<'_>, &PreRecordWords<'_>) -> Answer,
    ) -> Answer {
        let (tool, facts) = (self.screen.tool, self.held_facts());
        let words = PreRecordWords::new(tool, facts.size, self.catalog);
        let parts = pre_record_parts(tool, &words, facts.record_off);
        let items = hint_items(HintFor::Snap { stage: tool.stage(), control: false }, self.catalog);
        let hint = BarHint::Keys { items: &items, link: self.bar.link_words(self.catalog.text(HINT_ALL_KEYS)) };
        let bar = InstrumentBar { parts: &parts, hint, hovered: self.bar.hovered, pressed: self.bar.pressed };
        body(context, &bar, &words)
    }

    /// Lay the pre-record bar out in `work_area`, the area's note on its own
    /// plate under the keys, its countdown menu under its button while open.
    fn place_pre_record(&self, context: &mut RenderContext<'_>, work_area: LogicalRect) -> BarPlaced {
        let (menu_open, note) = (self.screen.tool.menu_open(), self.held_facts().note);
        self.with_pre_record_bar(context, |context, bar, words| {
            let mut placed = place_bar(context, bar, work_area, BAR_TOP_GAP);
            if let Some(note) = note {
                place_note(&|text, style| context.measure_text(text, style).width, &mut placed, note);
            }
            if menu_open {
                place_bar_menu(&mut placed, BarControl { part: COUNTDOWN_PART, option: 0 }, words.menu_length());
            }
            placed
        })
    }

    /// The marks over the frozen frame: the dim, the outline, its guides,
    /// handles and pin, and the plate naming what would be taken.
    fn paint_marks(&mut self, context: &mut RenderContext<'_>, space: FrameSpace, screen: LogicalRect) -> Result<(), RenderError> {
        let (palette, style, tool) = (self.palette, self.style, self.screen.tool);
        let shown = tool.shown().filter(|shown| !is_empty(shown.area) || tool.anchor().is_some());
        let lit = shown.map(|shown| space.rect(shown.area.left, shown.area.top, shown.area.right, shown.area.bottom));
        draw_dim(context, palette, screen, lit)?;
        let (Some(shown), Some(framed)) = (shown, lit) else {
            return Ok(());
        };
        match shown.taken {
            Taken::Area => {
                let edges: Vec<Edge> = shown.snapped.iter().map(|side| edge_of(side.side)).collect();
                draw_drawn(context, palette, framed, &edges)?;
                for side in &shown.snapped {
                    if let Catch::Content(run) = side.catch {
                        let (axis, at) = guide_line(side.side, shown.area);
                        draw_guide(context, (space, palette), Guide { axis, at, run: (run.start, run.end) })?;
                    }
                }
            }
            _ => {
                let trace = shown.trace.map(|window| space.rect(window.left, window.top, window.right, window.bottom));
                draw_lit(context, palette, framed, trace)?;
            }
        }
        if tool.held() {
            draw_handles(context, (palette, style), framed)?;
        }
        if let Some(anchor) = tool.anchor() {
            draw_pin(context, (palette, style), space.corner(anchor))?;
        }
        if is_empty(shown.area) || !self.names_here(shown.area) {
            return Ok(());
        }
        let words = readout_words(shown, (self.screen.titles, tool.found()), self.screen.screens.len(), self.catalog);
        let inside = matches!(shown.taken, Taken::Screen(_) | Taken::AllScreens);
        draw_snap_readout(context, (palette, style), (words, framed, screen), inside)?;
        Ok(())
    }

    /// Whether the plate naming `area` is on this screen: the one holding
    /// its top-left corner, or, where no screen does, the one holding the
    /// pointer.
    fn names_here(&self, area: VirtualRect) -> bool {
        let corner = VirtualPoint { x: area.left, y: area.top };
        let holder = |at: VirtualPoint| self.screen.screens.iter().find(|screen| screen.contains(at)).copied();
        let pointer = self.screen.tool.pointer();
        let named = holder(corner).or_else(|| pointer.and_then(holder));
        named == Some(self.screen.bounds)
    }
}

/// The edge a side of the selection marks.
fn edge_of(side: SnapSide) -> Edge {
    match side {
        SnapSide::Left => Edge::Left,
        SnapSide::Right => Edge::Right,
        SnapSide::Top => Edge::Top,
        SnapSide::Bottom => Edge::Bottom,
    }
}

/// The line of desktop pixels a side's guide runs on: the column just
/// inside a left side, the one just outside a right side, and likewise rows.
fn guide_line(side: SnapSide, area: VirtualRect) -> (Axis, i32) {
    match side {
        SnapSide::Left => (Axis::Horizontal, area.left),
        SnapSide::Right => (Axis::Horizontal, area.right - 1),
        SnapSide::Top => (Axis::Vertical, area.top),
        SnapSide::Bottom => (Axis::Vertical, area.bottom - 1),
    }
}

impl LayerPainter for CapturePainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let bounds = self.screen.bounds;
        let whole = VirtualRect { left: 0, top: 0, right: bounds.right - bounds.left, bottom: bounds.bottom - bounds.top };
        (self.frame)(context, whole, LogicalPoint { x: 0.0, y: 0.0 }, 1)?;
        let origin = VirtualPoint { x: bounds.left, y: bounds.top };
        let space = FrameSpace::new(origin, context.dpi_scale());
        let size = context.bar_size();
        let screen = LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
        self.paint_marks(context, space, screen)?;
        draw_screen_mark(context, self.palette, false)?;
        if let Some(shown) = self.screen.loupe {
            let kit = LoupeKit { space, palette: self.palette, style: self.style };
            draw_loupe(context, kit, shown, &mut *self.frame)?;
        }
        let placed = self.screen.work_area.map(|work| {
            let work_area = space.rect(work.left, work.top, work.right, work.bottom);
            if self.screen.tool.held() {
                return self.place_pre_record(context, work_area);
            }
            let menu_open = self.screen.tool.menu_open();
            self.with_bar(context, |context, bar, words| {
                let mut placed = place_bar(context, bar, work_area, BAR_TOP_GAP);
                // A mode shown by its glyph alone is named by its tip.
                if let Some(BarPart::Choice { options, .. }) = bar.parts.get(MODES_PART) {
                    let unnamed = options.iter().enumerate().filter(|(_, (_, label))| label.is_empty());
                    for (option, _) in unnamed {
                        placed.add_tip(BarControl { part: MODES_PART, option }, words.mode_label(option));
                    }
                }
                if menu_open {
                    place_bar_menu(&mut placed, BarControl { part: DELAY_PART, option: 0 }, words.delays.len());
                }
                placed
            })
        });
        self.bar.placed_now(placed);
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        self.bar.scene(BAR_LAYER, self.screen.phase)
    }

    fn settled_scene(&mut self) -> Option<LayerScene> {
        self.bar.settled_scene(self.screen.phase)
    }

    fn paint_layer(&mut self, key: LayerKey, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let Some(placed) = self.bar.placed.clone().filter(|_| key == BAR_LAYER) else {
            return Ok(());
        };
        let (palette, style, hovered, tool) = (self.palette, self.style, self.bar.hovered, self.screen.tool);
        if tool.held() {
            let note = self.held_facts().note;
            return self.with_pre_record_bar(context, |context, bar, words| {
                draw_bar(context, (palette, style), bar, &placed)?;
                note.map_or(Ok(()), |note| draw_note(context, (palette, style), &placed, note))?;
                draw_bar_menu(context, (palette, style), &placed, (&words.menu_items(tool), hovered))
            });
        }
        self.with_bar(context, |context, bar, words| {
            draw_bar(context, (palette, style), bar, &placed)?;
            draw_bar_menu(context, (palette, style), &placed, (&words.menu_items(tool), hovered))
        })
    }
}
