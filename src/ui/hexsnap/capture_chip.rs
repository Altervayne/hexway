//! Hexsnap's chip, in the run chip's family: a card for a capture, with its
//! thumbnail, what became of it, a second line and its actions (Open and
//! Show in folder, Choose a folder... when it was not saved, Copy text for
//! text not copied), or a line for a note (a delay counting down, a
//! fullscreen app, screens that changed, text copied or none found, no
//! recognition language). Either has its close in the top-right corner, and
//! a capture's chip ends its actions with the History link (see
//! `capture_chip_actions`). The window takes clicks and never focus; what a
//! click chose comes back as a `ChipAction`.

// -- Crate Imports --
use super::capture_chip_actions::{ACTION, action_width, actions_width};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, Glyph, GlyphFinish, LogicalPoint, LogicalRect, LogicalSize, MeasureContext, RenderContext,
    Shadow, Shape, TextAlignment, TextStyle,
};
use crate::screen_tools::VirtualRect;
use crate::ui::PointerEvent;
use crate::ui::controls::centred_box;
use crate::ui::glyphs::glyph_edit::{CLOSE, LETTERS};
use crate::ui::glyphs::glyph_instruments::CLOCK;
use crate::ui::glyphs::glyph_settings::INFO;
use crate::ui::instruments::frame_space::FrameDrawer;

/// The margin round the plate its elevation is drawn in, the card's padding,
/// the thumbnail, the gap after it, the card's narrowest and widest, a
/// line's height, the close button, and a note's glyph.
const MARGIN: f32 = 8.0;
const PADDING: f32 = 12.0;
pub const THUMBNAIL: (f32, f32) = (80.0, 56.0);
const THUMBNAIL_GAP: f32 = 12.0;
pub(super) const CARD_WIDTH: (f32, f32) = (336.0, 480.0);
const LINE_HEIGHT: f32 = 32.0;
const CLOSE_SIDE: f32 = 20.0;
const NOTE_GLYPH: f32 = 14.0;

/// What a click on the chip asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipAction {
    Open,
    ShowInFolder,
    ChooseFolder,
    /// Windows' language settings, where a recognition language is added.
    LanguageSettings,
    /// Copy the text read from a capture, which was not copied.
    CopyText,
    /// Copy a recording's file as a file.
    CopyFile,
    /// The modules' history, an icon button that ends the actions.
    History,
    Close,
}

/// What the chip shows.
#[derive(Clone, Debug, PartialEq)]
pub enum ChipFace {
    /// A capture: its thumbnail's size in pixels when one is there, the
    /// first line, the second, and the actions with their words, the first
    /// one primary.
    Card { thumbnail: Option<(u32, u32)>, title: String, detail: String, actions: Vec<(ChipAction, String)> },
    /// A note: the glyph before it, its words and an action.
    Line { mark: NoteMark, text: String, action: Option<(ChipAction, String)> },
}

impl ChipFace {
    /// The face without its History link.
    pub fn without_history(self) -> ChipFace {
        let kept = |(action, _): &(ChipAction, String)| *action != ChipAction::History;
        match self {
            ChipFace::Card { thumbnail, title, detail, mut actions } => {
                actions.retain(kept);
                ChipFace::Card { thumbnail, title, detail, actions }
            }
            ChipFace::Line { mark, text, action } => ChipFace::Line { mark, text, action: action.filter(kept) },
        }
    }
}

/// The glyph before a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteMark {
    /// A delay counting down.
    Clock,
    /// Text read from a capture, or none found.
    Letters,
    /// Something to set up in Windows.
    Info,
    None,
}

impl NoteMark {
    fn glyph(self) -> Option<&'static Glyph> {
        match self {
            NoteMark::Clock => Some(&CLOCK),
            NoteMark::Letters => Some(&LETTERS),
            NoteMark::Info => Some(&INFO),
            NoteMark::None => None,
        }
    }
}

/// The chip's pointer state and where its buttons were drawn.
#[derive(Debug, Default)]
pub struct CaptureChip {
    pub(super) hits: Vec<(LogicalRect, ChipAction)>,
    pub(super) hover: Option<ChipAction>,
    pressed: Option<ChipAction>,
    /// The pointer is over the window.
    pointer_on: bool,
}

pub(super) fn width_of(measure: &MeasureContext, text: &str, style: TextStyle) -> f32 {
    measure.measure_text(text, style).width.ceil()
}

/// The width a card's text column asks for before the card's own limits
/// apply: its words or its actions, and the close's corner.
pub(super) fn card_needs(measure: &MeasureContext, title: &str, detail: &str, actions: &[(ChipAction, String)]) -> f32 {
    let words = width_of(measure, title, TextStyle::BodyStrong).max(width_of(measure, detail, TextStyle::Caption));
    words.max(actions_width(measure, actions)) + CLOSE_SIDE + 8.0
}

/// Whether a card's words and actions fit its widest, with nothing cut: a
/// line is not held to it. The copy budgets are held to it.
#[cfg(test)]
pub fn card_fits(measure: &MeasureContext, face: &ChipFace) -> bool {
    match face {
        ChipFace::Card { thumbnail, title, detail, actions } => {
            let thumb = if thumbnail.is_some() { THUMBNAIL.0 + THUMBNAIL_GAP } else { 0.0 };
            PADDING * 2.0 + thumb + card_needs(measure, title, detail, actions) <= CARD_WIDTH.1
        }
        ChipFace::Line { .. } => true,
    }
}

/// The window's size for `face`, its margin included, no wider than `room`.
pub fn chip_size(measure: &MeasureContext, face: &ChipFace, room: f32) -> LogicalSize {
    let (width, height) = match face {
        ChipFace::Card { thumbnail, title, detail, actions, .. } => {
            let thumb = if thumbnail.is_some() { THUMBNAIL.0 + THUMBNAIL_GAP } else { 0.0 };
            let text = card_needs(measure, title, detail, actions);
            let height = PADDING * 2.0 + THUMBNAIL.1.max(20.0 + 2.0 + 16.0 + if actions.is_empty() { 0.0 } else { 6.0 + ACTION });
            ((PADDING * 2.0 + thumb + text).clamp(CARD_WIDTH.0, CARD_WIDTH.1), height)
        }
        ChipFace::Line { mark, text, action } => {
            let glyph = if mark.glyph().is_some() { NOTE_GLYPH + 8.0 } else { 0.0 };
            let action = action.as_ref().map_or(0.0, |action| action_width(measure, action) + 12.0);
            (10.0 + glyph + width_of(measure, text, TextStyle::Caption) + action + 8.0 + CLOSE_SIDE + 6.0, LINE_HEIGHT)
        }
    };
    LogicalSize { width: (width + MARGIN * 2.0).min(room.max(CARD_WIDTH.0)), height: height + MARGIN * 2.0 }
}

impl CaptureChip {
    /// Draw `face` filling the window, its thumbnail by `thumbnail` from the
    /// device; every click's place is kept for `on_pointer`.
    pub fn draw(
        &mut self,
        context: &mut RenderContext<'_>,
        (palette, style): (&Palette, BarStyle),
        face: &ChipFace,
        thumbnail: FrameDrawer<'_>,
    ) -> Result<(), RenderError> {
        self.hits.clear();
        let size = context.bar_size();
        let chip = LogicalRect { left: MARGIN, top: MARGIN, right: size.width - MARGIN, bottom: size.height - MARGIN };
        let rounded = |bounds: LogicalRect, radius: f32| match style {
            BarStyle::Premium => Shape::RoundedRect { bounds, radius },
            BarStyle::Console => Shape::Chamfer { bounds, cut: 4.0 },
        };
        let plate = rounded(chip, 8.0);
        context.draw_shadow(&[plate], Shadow { offset: LogicalPoint { x: 0.0, y: 2.0 }, blur: 8.0, color: palette.shadow_key })?;
        context.fill_shape(&plate, Fill::VerticalGradient { top: palette.raised_top, bottom: palette.raised_bottom })?;
        context.outline_shape(&plate, palette.stroke_subtle)?;
        let finish = if style == BarStyle::Premium { GlyphFinish::Round } else { GlyphFinish::Square };
        let close_top = match face {
            ChipFace::Card { .. } => chip.top + 8.0,
            ChipFace::Line { .. } => chip.top + (LINE_HEIGHT - CLOSE_SIDE) / 2.0,
        };
        let close = LogicalRect { left: chip.right - 8.0 - CLOSE_SIDE, top: close_top, right: chip.right - 8.0, bottom: close_top + CLOSE_SIDE };
        if self.hover == Some(ChipAction::Close) {
            context.fill_shape(&rounded(close, 4.0), Fill::Solid(palette.surface_control))?;
        }
        context.stroke_glyph(&CLOSE, centred_box(close, 10.0), palette.text_tertiary, finish)?;
        self.hits.push((close, ChipAction::Close));
        match face {
            ChipFace::Card { thumbnail: picture, title, detail, actions, .. } => {
                let mut left = chip.left + PADDING;
                if let Some((width, height)) = picture {
                    let frame = LogicalRect { left, top: chip.top + PADDING, right: left + THUMBNAIL.0, bottom: chip.top + PADDING + THUMBNAIL.1 };
                    context.fill_rect(frame, palette.surface_control)?;
                    let scale = context.dpi_scale();
                    let (shown_width, shown_height) = (scale.physical_to_logical(*width as i32), scale.physical_to_logical(*height as i32));
                    let corner = LogicalPoint { x: frame.left + (THUMBNAIL.0 - shown_width) / 2.0, y: frame.top + (THUMBNAIL.1 - shown_height) / 2.0 };
                    let whole = VirtualRect { left: 0, top: 0, right: *width as i32, bottom: *height as i32 };
                    thumbnail(context, whole, LogicalPoint { x: scale.snap(corner.x), y: scale.snap(corner.y) }, 1)?;
                    context.outline_shape(&Shape::Rect(frame), palette.stroke_subtle)?;
                    left = frame.right + THUMBNAIL_GAP;
                }
                let right = close.left - 8.0;
                let mut top = chip.top + PADDING;
                let line = |top: f32, height: f32| LogicalRect { left, top, right, bottom: top + height };
                context.draw_text(title, TextStyle::BodyStrong, line(top, 20.0), palette.text_primary, TextAlignment::Leading)?;
                top += 22.0;
                context.draw_text(detail, TextStyle::Caption, line(top, 16.0), palette.text_secondary, TextAlignment::Leading)?;
                top += 22.0;
                self.draw_actions(context, (palette, style), actions, (left, top), true)?;
            }
            ChipFace::Line { mark, text, action } => {
                let middle = (chip.top + chip.bottom) / 2.0;
                let mut left = chip.left + 10.0;
                if let Some(glyph) = mark.glyph() {
                    let glyph_box = LogicalRect { left, top: middle - NOTE_GLYPH / 2.0, right: left + NOTE_GLYPH, bottom: middle + NOTE_GLYPH / 2.0 };
                    context.stroke_glyph(glyph, glyph_box, palette.text_secondary, finish)?;
                    left = glyph_box.right + 8.0;
                }
                let words = width_of_context(context, text);
                let row = LogicalRect { left, top: middle - 8.0, right: left + words + 1.0, bottom: middle + 8.0 };
                context.draw_text(text, TextStyle::Caption, row, palette.text_primary, TextAlignment::Leading)?;
                if let Some(action) = action {
                    let at = (row.right + 12.0, middle - ACTION / 2.0);
                    self.draw_actions(context, (palette, style), std::slice::from_ref(action), at, false)?;
                }
            }
        }
        Ok(())
    }

    /// A pointer event in the window's DIPs: whether to draw again, and the
    /// action a click completed.
    pub fn on_pointer(&mut self, event: PointerEvent) -> (bool, Option<ChipAction>) {
        let before = (self.hover, self.pressed);
        let mut chosen = None;
        match event {
            PointerEvent::Moved { position } => (self.hover, self.pointer_on) = (self.hit(position), true),
            PointerEvent::Exited => (self.hover, self.pressed, self.pointer_on) = (None, None, false),
            PointerEvent::Pressed { position } => self.pressed = self.hit(position),
            PointerEvent::Released { position } => {
                let hit = self.hit(position);
                if hit.is_some() && hit == self.pressed.take() {
                    chosen = hit;
                }
            }
        }
        ((self.hover, self.pressed) != before, chosen)
    }

    /// Whether the pointer is on the chip: it stays while it is.
    pub fn hovered(&self) -> bool {
        self.pointer_on
    }

    /// The pointer left with the chip, which went: nothing is lit or held.
    pub fn let_go(&mut self) {
        (self.hover, self.pressed, self.pointer_on) = (None, None, false);
    }

    fn hit(&self, position: LogicalPoint) -> Option<ChipAction> {
        self.hits.iter().find(|(bounds, _)| bounds.contains(position)).map(|(_, action)| *action)
    }
}

pub(super) fn width_of_context(context: &RenderContext<'_>, text: &str) -> f32 {
    context.measure_text(text, TextStyle::Caption).width.ceil()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CaptureChip, ChipAction};
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::PointerEvent;

    #[test]
    fn a_click_chooses_the_action_it_began_and_ended_on() {
        let hits = vec![
            (LogicalRect { left: 0.0, top: 0.0, right: 20.0, bottom: 20.0 }, ChipAction::Close),
            (LogicalRect { left: 30.0, top: 0.0, right: 80.0, bottom: 20.0 }, ChipAction::Open),
        ];
        let mut chip = CaptureChip { hits, ..CaptureChip::default() };
        let at = |x: f32| LogicalPoint { x, y: 10.0 };
        assert_eq!(chip.on_pointer(PointerEvent::Moved { position: at(40.0) }), (true, None));
        assert!(chip.hovered());
        chip.on_pointer(PointerEvent::Pressed { position: at(40.0) });
        assert_eq!(chip.on_pointer(PointerEvent::Released { position: at(10.0) }).1, None, "ended elsewhere");
        chip.on_pointer(PointerEvent::Pressed { position: at(10.0) });
        assert_eq!(chip.on_pointer(PointerEvent::Released { position: at(12.0) }).1, Some(ChipAction::Close));
        chip.on_pointer(PointerEvent::Exited);
        assert!(!chip.hovered());
    }

    #[test]
    fn a_face_without_its_history_link_keeps_every_other_action() {
        use super::{ChipFace, NoteMark};
        let link = (ChipAction::History, "History".to_owned());
        let card = ChipFace::Card {
            thumbnail: None,
            title: "t".to_owned(),
            detail: "d".to_owned(),
            actions: vec![(ChipAction::Open, "Open".to_owned()), link.clone()],
        };
        let ChipFace::Card { actions, .. } = card.without_history() else { panic!("a card") };
        assert_eq!(actions.iter().map(|(action, _)| *action).collect::<Vec<_>>(), [ChipAction::Open]);
        let line = ChipFace::Line { mark: NoteMark::Letters, text: "x".to_owned(), action: Some(link) };
        assert_eq!(line.without_history(), ChipFace::Line { mark: NoteMark::Letters, text: "x".to_owned(), action: None });
        let other = ChipFace::Line { mark: NoteMark::Info, text: "x".to_owned(), action: Some((ChipAction::LanguageSettings, "s".to_owned())) };
        assert_eq!(other.clone().without_history(), other, "another action stays");
    }

    #[test]
    fn the_history_button_names_its_place_for_its_tip_only_while_the_pointer_is_on_it() {
        let history = LogicalRect { left: 100.0, top: 0.0, right: 126.0, bottom: 20.0 };
        let hits = vec![
            (LogicalRect { left: 30.0, top: 0.0, right: 80.0, bottom: 20.0 }, ChipAction::Open),
            (history, ChipAction::History),
        ];
        let mut chip = CaptureChip { hits, ..CaptureChip::default() };
        let at = |x: f32| LogicalPoint { x, y: 10.0 };
        assert_eq!(chip.history_hovered(), None);
        chip.on_pointer(PointerEvent::Moved { position: at(40.0) });
        assert_eq!(chip.history_hovered(), None, "another button has no tip here");
        chip.on_pointer(PointerEvent::Moved { position: at(110.0) });
        assert_eq!(chip.history_hovered(), Some(history));
        chip.on_pointer(PointerEvent::Pressed { position: at(110.0) });
        assert_eq!(chip.on_pointer(PointerEvent::Released { position: at(112.0) }).1, Some(ChipAction::History));
        chip.on_pointer(PointerEvent::Exited);
        assert_eq!(chip.history_hovered(), None);
    }
}
