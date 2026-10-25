//! A tray icon's balloon on Hexway's own banner, shown only when Windows
//! could not be told of it: the icon and its app's name with "now", then the
//! balloon's title behind a warning or an error mark when the app asked for
//! one, then its words, three lines at most. Other apps' words show as they
//! wrote them. The whole banner is the app's click; the close mark, drawn
//! while the pointer is over the banner, sends it away. It never takes the
//! focus.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, MeasureContext, RenderContext, Shadow, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::PointerEvent;
use crate::ui::bar::{TRAY_ICON, draw_unreadable_picture as draw_unreadable, tray_picture_key};
use crate::ui::controls::wrap;
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::glyphs::shell_glyphs::{BALLOON_ERROR, BALLOON_WARNING};

/// The banner's width, the room around it its shadow draws in, its
/// padding, and the most lines its words take.
const BANNER_WIDTH: f32 = 360.0;
const MARGIN: f32 = 8.0;
const PADDING: f32 = 16.0;
const MOST_LINES: usize = 3;
/// The header, the gap under it, the title, a line of words, the close mark.
const HEADER: f32 = 16.0;
const GAP: f32 = 4.0;
const TITLE: f32 = 20.0;
const LINE: f32 = 20.0;
const CLOSE_SIDE: f32 = 24.0;
/// Where the words start, past the icon or the title's mark.
const WORDS_LEFT: f32 = PADDING + TRAY_ICON + 8.0;

/// The mark a balloon asked for, from its `NIIF_*` flags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BalloonMark {
    None,
    Warning,
    Error,
}

impl BalloonMark {
    /// The mark the low bits of `flags` name; a picture of the app's own
    /// shows as no mark.
    pub fn of(flags: u32) -> BalloonMark {
        match flags & 0x0F {
            2 => BalloonMark::Warning,
            3 => BalloonMark::Error,
            _ => BalloonMark::None,
        }
    }
}

/// What a click on the banner chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BannerPart {
    /// The banner itself: the app hears its balloon was clicked.
    Body,
    /// The close mark: it goes as if it timed out.
    Close,
}

/// One banner as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct BalloonBanner {
    /// The app's name, its title and its words, as it wrote them, and "now".
    words: (String, String, String, String),
    mark: BalloonMark,
    /// The icon's picture, by its serial and the ink a dark one is re-inked
    /// to; `None` draws the hollow hexagon of a picture that never read.
    picture: Option<(u64, u32)>,
    style: BarStyle,
    lines: Vec<String>,
    hits: Vec<(LogicalRect, BannerPart)>,
    hover: Option<BannerPart>,
    pressed: Option<BannerPart>,
}

impl BalloonBanner {
    pub fn new(
        (app, title, text, now): (String, String, String, String),
        flags: u32,
        picture: Option<(u64, u32)>,
        style: BarStyle,
    ) -> BalloonBanner {
        BalloonBanner {
            words: (app, title, text, now),
            mark: BalloonMark::of(flags),
            picture,
            style,
            lines: Vec::new(),
            hits: Vec::new(),
            hover: None,
            pressed: None,
        }
    }

    /// The window's size in DIPs, the banner and the room around it; its
    /// words are wrapped to it here.
    pub fn window_size(&mut self, measure: &MeasureContext<'_>) -> (f32, f32) {
        let body = |text: &str| measure.measure_text(text, TextStyle::Body).width;
        let mut lines = wrap(&body, &self.words.2, BANNER_WIDTH - WORDS_LEFT - PADDING);
        lines.retain(|line| !line.trim().is_empty());
        if lines.len() > MOST_LINES {
            lines.truncate(MOST_LINES);
            if let Some(last) = lines.last_mut() {
                last.push_str("...");
            }
        }
        self.lines = lines;
        (BANNER_WIDTH + MARGIN * 2.0, self.height() + MARGIN * 2.0)
    }

    fn height(&self) -> f32 {
        PADDING + HEADER + GAP + TITLE + LINE * self.lines.len() as f32 + PADDING
    }

    /// The serial of the icon's picture it draws, when it draws one.
    pub fn picture_serial(&self) -> Option<u64> {
        self.picture.map(|(serial, _)| serial)
    }

    /// Whether the pointer is over the banner: its time waits.
    pub fn hovered(&self) -> bool {
        self.hover.is_some()
    }

    /// Draw the banner filling its window.
    pub fn draw(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        self.hits.clear();
        let plate_box = LogicalRect { left: MARGIN, top: MARGIN, right: MARGIN + BANNER_WIDTH, bottom: MARGIN + self.height() };
        let plate = match self.style {
            BarStyle::Premium => Shape::RoundedRect { bounds: plate_box, radius: 12.0 },
            BarStyle::Console => Shape::Chamfer { bounds: plate_box, cut: 12.0 },
        };
        let shadow = Shadow { offset: LogicalPoint { x: 0.0, y: 2.0 }, blur: 8.0, color: palette.shadow_key };
        context.draw_shadow(&[plate], shadow)?;
        context.fill_shape(&plate, Fill::VerticalGradient { top: palette.raised_top, bottom: palette.raised_bottom })?;
        let frame = if self.style == BarStyle::Console { palette.stroke_strong } else { palette.stroke_subtle };
        context.outline_shape(&plate, frame)?;
        if self.style == BarStyle::Console {
            let rail = LogicalRect { right: plate_box.left + 2.0, top: plate_box.top + 12.0, bottom: plate_box.bottom - 12.0, ..plate_box };
            context.fill_rect(rail, palette.accent)?;
        }
        self.hits.push((plate_box, BannerPart::Body));
        let at = |left: f32, top: f32, right: f32, height: f32| LogicalRect {
            left: plate_box.left + left,
            top: plate_box.top + top,
            right: plate_box.left + right,
            bottom: plate_box.top + top + height,
        };
        let icon = at(PADDING, PADDING, PADDING + TRAY_ICON, HEADER);
        match self.picture {
            Some((serial, ink)) => {
                let pixels = context.dpi_scale().logical_to_physical(TRAY_ICON).max(1) as u32;
                context.draw_image(tray_picture_key(serial, pixels, ink), icon, 1.0)?;
            }
            None => draw_unreadable(context, icon, palette.text_tertiary)?,
        }
        let close = at(BANNER_WIDTH - PADDING - CLOSE_SIDE + 4.0, PADDING - 4.0, BANNER_WIDTH - PADDING + 4.0, CLOSE_SIDE);
        let (app, title, _, now) = &self.words;
        let now_width = context.measure_text(now, TextStyle::Caption).width.ceil();
        let now_box = at(close.left - plate_box.left - 8.0 - now_width, PADDING, close.left - plate_box.left - 8.0, HEADER);
        context.draw_text(now, TextStyle::Caption, now_box, palette.text_tertiary, TextAlignment::Leading)?;
        let app_box = at(WORDS_LEFT, PADDING, now_box.left - plate_box.left - 8.0, HEADER);
        context.draw_text(app, TextStyle::Caption, app_box, palette.text_secondary, TextAlignment::Leading)?;
        if self.hover.is_some() {
            if self.hover == Some(BannerPart::Close) {
                let fill = if self.pressed == Some(BannerPart::Close) { palette.surface_pressed } else { palette.surface_control };
                context.fill_shape(&Shape::RoundedRect { bounds: close, radius: 6.0 }, Fill::Solid(fill))?;
            }
            let glyph = LogicalRect { left: close.left + 7.0, top: close.top + 7.0, right: close.right - 7.0, bottom: close.bottom - 7.0 };
            let finish = if self.style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round };
            context.stroke_glyph(&CLOSE, glyph, palette.text_secondary, finish)?;
        }
        self.hits.insert(0, (close, BannerPart::Close));
        let title_top = PADDING + HEADER + GAP;
        let (glyph, ink) = match self.mark {
            BalloonMark::None => (None, palette.text_primary),
            BalloonMark::Warning => (Some(&BALLOON_WARNING), palette.text_primary),
            BalloonMark::Error => (Some(&BALLOON_ERROR), palette.status_critical),
        };
        if let Some(glyph) = glyph {
            let mark = at(PADDING, title_top + 2.0, PADDING + TRAY_ICON, TRAY_ICON);
            context.stroke_glyph(glyph, mark, ink, GlyphFinish::Round)?;
        }
        let title_box = at(WORDS_LEFT, title_top, BANNER_WIDTH - PADDING, TITLE);
        context.draw_text(title, TextStyle::BodyStrong, title_box, palette.text_primary, TextAlignment::Leading)?;
        for (index, line) in self.lines.iter().enumerate() {
            let line_box = at(WORDS_LEFT, title_top + TITLE + LINE * index as f32, BANNER_WIDTH - PADDING, LINE);
            context.draw_text(line, TextStyle::Body, line_box, palette.text_primary, TextAlignment::Leading)?;
        }
        Ok(())
    }

    /// Fold a pointer event in (window DIPs). Returns whether to draw again
    /// and what a completed click chose.
    pub fn on_pointer(&mut self, event: PointerEvent) -> (bool, Option<BannerPart>) {
        let before = (self.hover, self.pressed);
        let mut chosen = None;
        match event {
            PointerEvent::Moved { position } => self.hover = self.hit(position),
            PointerEvent::Exited => (self.hover, self.pressed) = (None, None),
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

    fn hit(&self, position: LogicalPoint) -> Option<BannerPart> {
        self.hits.iter().find(|(bounds, _)| bounds.contains(position)).map(|(_, part)| *part)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BalloonBanner, BalloonMark, BannerPart};
    use crate::config::BarStyle;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::PointerEvent;

    fn banner() -> BalloonBanner {
        let words = ("Sync".to_owned(), "Sync paused".to_owned(), "Paused on a metered network.".to_owned(), "now".to_owned());
        BalloonBanner::new(words, 2, None, BarStyle::Premium)
    }

    #[test]
    fn the_flags_name_the_mark_and_an_app_s_own_picture_shows_none() {
        assert_eq!(BalloonMark::of(0), BalloonMark::None);
        assert_eq!(BalloonMark::of(1), BalloonMark::None, "information");
        assert_eq!(BalloonMark::of(2), BalloonMark::Warning);
        assert_eq!(BalloonMark::of(3 | 0x10), BalloonMark::Error, "the sound bit aside");
        assert_eq!(BalloonMark::of(4), BalloonMark::None, "the app's own picture");
    }

    #[test]
    fn a_click_is_a_press_and_a_release_on_one_part_and_the_close_mark_wins_over_the_body() {
        let mut banner = banner();
        let body = LogicalRect { left: 8.0, top: 8.0, right: 368.0, bottom: 100.0 };
        let close = LogicalRect { left: 324.0, top: 20.0, right: 348.0, bottom: 44.0 };
        banner.hits = vec![(close, BannerPart::Close), (body, BannerPart::Body)];
        let at = |x, y| LogicalPoint { x, y };
        assert_eq!(banner.on_pointer(PointerEvent::Moved { position: at(330.0, 30.0) }), (true, None));
        assert!(banner.hovered());
        banner.on_pointer(PointerEvent::Pressed { position: at(330.0, 30.0) });
        assert_eq!(banner.on_pointer(PointerEvent::Released { position: at(330.0, 30.0) }).1, Some(BannerPart::Close));
        banner.on_pointer(PointerEvent::Pressed { position: at(100.0, 60.0) });
        assert_eq!(banner.on_pointer(PointerEvent::Released { position: at(330.0, 30.0) }).1, None, "a slip onto another part");
        banner.on_pointer(PointerEvent::Pressed { position: at(100.0, 60.0) });
        assert_eq!(banner.on_pointer(PointerEvent::Released { position: at(120.0, 70.0) }).1, Some(BannerPart::Body));
        banner.on_pointer(PointerEvent::Exited);
        assert!(!banner.hovered(), "its time runs again");
    }
}
