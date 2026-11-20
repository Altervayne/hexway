//! Text at a size of its own, for the marks of a document: a format per size
//! and weight, made on first use and kept; lines that break only where the
//! text breaks them; the caret's place before any character and the character
//! under a point, for a text box; a layout kept for a canvas to draw again;
//! and drawing with grayscale antialiasing, since an exported image cannot
//! hold ClearType and the canvas shows what the file will hold.

// -- Std Imports --
use std::cell::RefCell;

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::{D2D1_DRAW_TEXT_OPTIONS_NO_SNAP, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_HIT_TEST_METRICS, DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP,
    IDWriteFactory, IDWriteFontCollection, IDWriteTextFormat, IDWriteTextLayout,
};
use windows::core::{BOOL, PCWSTR, w};
use windows_numerics::Vector2;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::geometry::{LogicalPoint, LogicalRect, LogicalSize};
use super::render_context::RenderContext;
use super::text::{MeasureContext, TextCore, text_error};
use super::text_format::{resolve_family, wide};
use super::text_style::{FontFamily, uniform_baseline};

/// The height of a line of sized text, in sizes.
const LINE_BOX: f32 = 1.25;
/// The size from which text takes the display optical size.
const DISPLAY_FROM: f32 = 28.0;
/// The sizes a format is made at: a size outside is held to them.
const SMALLEST: f32 = 1.0;
const LARGEST: f32 = 4096.0;
/// How many formats are kept before the store starts over.
const KEPT_FORMATS: usize = 16;
/// The width a character takes when measuring fails, in sizes.
const FALLBACK_SHARE: f32 = 0.5;

/// A run of text at a size of its own, in the units it is drawn in. Its
/// lines break at each `\n` and nowhere else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizedText<'a> {
    pub text: &'a str,
    pub size: f32,
    pub semibold: bool,
}

impl SizedText<'_> {
    /// The height of each line.
    pub fn line_height(&self) -> f32 {
        self.size.clamp(SMALLEST, LARGEST) * LINE_BOX
    }

    /// How many lines the text takes: one more than its breaks.
    pub fn lines(&self) -> usize {
        self.text.matches('\n').count() + 1
    }

    /// The characters from the start of the line holding the character
    /// boundary `index` to its end, before its break.
    fn line_around(&self, index: usize) -> (usize, usize) {
        let characters: Vec<char> = self.text.chars().collect();
        let index = index.min(characters.len());
        let start = characters[..index].iter().rposition(|character| *character == '\n').map_or(0, |at| at + 1);
        let end = characters[index..].iter().position(|character| *character == '\n').map_or(characters.len(), |at| index + at);
        (start, end)
    }
}

/// The UTF-16 offset of the character boundary `index` in `text`.
fn utf16_offset(text: &str, index: usize) -> u32 {
    text.chars().take(index).map(|character| character.len_utf16() as u32).sum()
}

/// The character boundary at or after the UTF-16 offset `offset` in `text`.
fn character_index(text: &str, offset: u32) -> usize {
    let mut reached = 0u32;
    text.chars().take_while(|character| {
        let before = reached;
        reached += character.len_utf16() as u32;
        before < offset
    })
    .count()
}

/// Sized text laid out once, for a canvas to draw frame after frame without
/// laying it out again, and its extent: the widest line's width and the
/// lines' height.
#[derive(Clone, Debug, PartialEq)]
pub struct SizedLayout {
    layout: IDWriteTextLayout,
    pub extent: LogicalSize,
}

// ###########
// # Formats #
// ###########

/// The formats sized text has asked for, by size and weight, and the system
/// collection their families resolve against.
pub(super) struct SizedFormats {
    collection: IDWriteFontCollection,
    kept: RefCell<Vec<(u32, bool, IDWriteTextFormat)>>,
}

impl SizedFormats {
    pub(super) fn new(collection: IDWriteFontCollection) -> SizedFormats {
        SizedFormats { collection, kept: RefCell::new(Vec::new()) }
    }

    /// The format of `size` and weight, made the first time it is asked for.
    fn format(&self, factory: &IDWriteFactory, size: f32, semibold: bool) -> Result<IDWriteTextFormat, Error> {
        let size = size.clamp(SMALLEST, LARGEST);
        let key = (size.to_bits(), semibold);
        if let Some((.., format)) = self.kept.borrow().iter().find(|(bits, weight, _)| (*bits, *weight) == key) {
            return Ok(format.clone());
        }
        let format = create_sized_format(factory, &self.collection, size, semibold)?;
        let mut kept = self.kept.borrow_mut();
        if kept.len() >= KEPT_FORMATS {
            kept.clear();
        }
        kept.push((key.0, key.1, format.clone()));
        Ok(format)
    }
}

/// A format of `size`: the text optical size, the display one from
/// `DISPLAY_FROM`, never wrapped, and a uniform line box of `LINE_BOX` sizes
/// with the baseline placed as CSS does.
fn create_sized_format(
    factory: &IDWriteFactory,
    collection: &IDWriteFontCollection,
    size: f32,
    semibold: bool,
) -> Result<IDWriteTextFormat, Error> {
    let weight = if semibold { DWRITE_FONT_WEIGHT_SEMI_BOLD } else { DWRITE_FONT_WEIGHT_NORMAL };
    let family = if size >= DISPLAY_FROM { FontFamily::Display } else { FontFamily::Text };
    let (family_name, metrics) = resolve_family(collection, family, weight)?;
    let wide_name = wide(family_name);
    // SAFETY: the system collection (`None`) and a null-terminated family name.
    let format = unsafe {
        factory.CreateTextFormat(
            PCWSTR(wide_name.as_ptr()),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        )
    }
    .map_err(text_error)?;
    let design_units = f32::from(metrics.designUnitsPerEm.max(1));
    let ascent = f32::from(metrics.ascent) * size / design_units;
    let descent = f32::from(metrics.descent) * size / design_units;
    let line_box = size * LINE_BOX;
    // SAFETY: configures the format just created.
    unsafe {
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).map_err(text_error)?;
        format
            .SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line_box, uniform_baseline(line_box, ascent, descent))
            .map_err(text_error)?;
    }
    Ok(format)
}

// ##########
// # Layout #
// ##########

impl TextCore {
    /// A transient layout of `sized`, unbounded.
    fn sized_layout(&self, sized: SizedText<'_>) -> Result<IDWriteTextLayout, Error> {
        let format = self.sized.format(&self.factory, sized.size, sized.semibold)?;
        let encoded: Vec<u16> = sized.text.encode_utf16().collect();
        // SAFETY: a valid format; `encoded` outlives the call.
        unsafe { self.factory.CreateTextLayout(&encoded, &format, f32::MAX, f32::MAX) }.map_err(text_error)
    }

    /// `sized` laid out and measured, kept to draw again.
    fn kept_layout(&self, sized: SizedText<'_>) -> Result<SizedLayout, Error> {
        let layout = self.sized_layout(sized)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: a valid layout writes its metrics into `metrics`.
        unsafe { layout.GetMetrics(&mut metrics) }.map_err(text_error)?;
        let extent = LogicalSize { width: metrics.widthIncludingTrailingWhitespace, height: sized.lines() as f32 * sized.line_height() };
        Ok(SizedLayout { layout, extent })
    }

    fn sized_caret(&self, sized: SizedText<'_>, index: usize) -> Result<LogicalRect, Error> {
        let (start, _) = sized.line_around(index);
        let top = sized.text.chars().take(index).filter(|character| *character == '\n').count() as f32 * sized.line_height();
        let mut x = 0.0f32;
        if index > start {
            let layout = self.sized_layout(sized)?;
            let (mut y, mut metrics) = (0.0f32, DWRITE_HIT_TEST_METRICS::default());
            // SAFETY: a valid layout writes the trailing edge of the character
            // before the caret, a UTF-16 offset inside its own text.
            unsafe { layout.HitTestTextPosition(utf16_offset(sized.text, index - 1), true, &mut x, &mut y, &mut metrics) }
                .map_err(text_error)?;
        }
        Ok(LogicalRect { left: x, top, right: x, bottom: top + sized.line_height() })
    }

    fn sized_hit(&self, sized: SizedText<'_>, at: LogicalPoint) -> Result<usize, Error> {
        let line_height = sized.line_height();
        let line = (at.y / line_height).floor().clamp(0.0, (sized.lines() - 1) as f32);
        let line_start = sized.text.split('\n').take(line as usize).map(|text| text.chars().count() + 1).sum::<usize>();
        let (start, end) = sized.line_around(line_start);
        let layout = self.sized_layout(sized)?;
        let (mut trailing, mut inside, mut metrics) = (BOOL::default(), BOOL::default(), DWRITE_HIT_TEST_METRICS::default());
        // SAFETY: a valid layout writes the cluster under the point.
        unsafe { layout.HitTestPoint(at.x, (line + 0.5) * line_height, &mut trailing, &mut inside, &mut metrics) }
            .map_err(text_error)?;
        let offset = metrics.textPosition + if trailing.as_bool() { metrics.length } else { 0 };
        Ok(character_index(sized.text, offset).clamp(start, end))
    }
}

// ################
// # Measurements #
// ################

impl MeasureContext<'_> {
    /// The width of the widest line of `sized` and the height of its lines.
    /// A failure measures half a size a character of the longest line, at
    /// least one, so a box round it never closes up.
    pub fn sized_extent(&self, sized: SizedText<'_>) -> LogicalSize {
        self.text_core.kept_layout(sized).map(|kept| kept.extent).unwrap_or_else(|_| {
            let longest = sized.text.split('\n').map(|line| line.chars().count()).max().unwrap_or(0);
            LogicalSize { width: longest.max(1) as f32 * sized.size * FALLBACK_SHARE, height: sized.lines() as f32 * sized.line_height() }
        })
    }

    /// `sized` laid out to keep and draw again; none when laying out fails.
    pub fn sized_layout(&self, sized: SizedText<'_>) -> Option<SizedLayout> {
        self.text_core.kept_layout(sized).ok()
    }

    /// The caret before the character boundary `index` of `sized`, as a rect
    /// no wide, the height of its line, from the text's top-left. A failure
    /// puts it at the start of the first line.
    pub fn sized_caret(&self, sized: SizedText<'_>, index: usize) -> LogicalRect {
        self.text_core
            .sized_caret(sized, index)
            .unwrap_or(LogicalRect { left: 0.0, top: 0.0, right: 0.0, bottom: sized.line_height() })
    }

    /// The character boundary of `sized` nearest `at`, from the text's
    /// top-left: on the line at that height, before the cluster whose half
    /// the point is in. A failure finds the start.
    pub fn sized_hit(&self, sized: SizedText<'_>, at: LogicalPoint) -> usize {
        self.text_core.sized_hit(sized, at).unwrap_or(0)
    }
}

// ###########
// # Drawing #
// ###########

impl RenderContext<'_> {
    /// A measurement handle over the device's text core.
    pub fn measure_context(&self) -> MeasureContext<'_> {
        self.device.text_core().measure_context()
    }

    /// Draw `sized` with its top-left at `at`, filled with `color`, antialiased
    /// in grayscale and never snapped to the pixel grid, so it scales with a
    /// document's view as its other marks do.
    pub fn draw_sized_text(&mut self, sized: SizedText<'_>, at: LogicalPoint, color: Color) -> Result<(), Error> {
        self.draw_sized_layout(&self.device.text_core().kept_layout(sized)?, at, color)
    }

    /// Draw a kept layout as `draw_sized_text` draws its text.
    pub fn draw_sized_layout(&mut self, kept: &SizedLayout, at: LogicalPoint, color: Color) -> Result<(), Error> {
        let brush = self.solid_brush(color)?;
        let layout = &kept.layout;
        let origin = Vector2 { X: self.bar_origin.x + at.x, Y: self.bar_origin.y + at.y };
        // SAFETY: draws a valid layout on the target in its frame, with the
        // antialiasing put back as it was.
        unsafe {
            let before = self.context.GetTextAntialiasMode();
            self.context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            self.context.DrawTextLayout(origin, layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NO_SNAP);
            self.context.SetTextAntialiasMode(before);
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SizedText, character_index, utf16_offset};
    use crate::render::{Color, LogicalPoint, LogicalRect, RenderDevice};

    fn sized(text: &str) -> SizedText<'_> {
        SizedText { text, size: 20.0, semibold: true }
    }

    #[test]
    fn offsets_count_utf16_and_come_back_as_characters() {
        let text = "a\u{1F600}b";
        assert_eq!((utf16_offset(text, 1), utf16_offset(text, 2), utf16_offset(text, 3)), (1, 3, 4));
        assert_eq!((character_index(text, 1), character_index(text, 3), character_index(text, 4)), (1, 2, 3));
    }

    #[test]
    fn lines_break_only_at_a_break_and_each_is_one_line_box_tall() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let one = measure.sized_extent(sized("Check the total"));
        let three = measure.sized_extent(sized("Check\n\nthe total"));
        assert_eq!(sized("a\n\nb").lines(), 3);
        assert_eq!((one.height, three.height), (25.0, 75.0));
        assert!(three.width < one.width && three.width > 0.0, "the widest line: {} of {}", three.width, one.width);
        let bigger = measure.sized_extent(SizedText { size: 40.0, ..sized("Check the total") });
        assert!(bigger.width > one.width * 1.8, "a size of its own");
    }

    #[test]
    fn every_caret_hit_at_its_own_place_finds_itself() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let text = sized("Ab c\n\nxy\u{1F600}z\n");
        let count = text.text.chars().count();
        for index in 0..=count {
            let caret = measure.sized_caret(text, index);
            let middle = LogicalPoint { x: caret.left, y: (caret.top + caret.bottom) / 2.0 };
            assert_eq!(measure.sized_hit(text, middle), index, "caret {index} at {caret:?}");
        }
        let past = measure.sized_hit(text, LogicalPoint { x: 900.0, y: 2.0 });
        assert_eq!(past, 4, "past a line's end: before its break");
        assert_eq!(measure.sized_hit(text, LogicalPoint { x: 4.0, y: 400.0 }), count, "below: the empty last line");
        let second = measure.sized_caret(text, 3);
        assert!(second.left > measure.sized_caret(text, 1).left, "carets move along the line");
    }

    #[test]
    fn sized_text_is_antialiased_in_grayscale() {
        let device = RenderDevice::new().expect("a render device");
        let side = 64;
        let drawn = device
            .draw_pixels(side, 96, |context| {
                let whole = LogicalRect { left: 0.0, top: 0.0, right: side as f32, bottom: side as f32 };
                context.fill_rect(whole, Color::from_rgb8(255, 255, 255))?;
                context.draw_sized_text(sized("Wg"), LogicalPoint { x: 4.3, y: 4.0 }, Color::from_rgb8(0, 0, 0))
            })
            .expect("drawn");
        let pixels: Vec<&[u8]> = drawn.bytes().chunks_exact(4).collect();
        assert!(pixels.iter().any(|pixel| pixel[0] < 64), "inked");
        assert!(pixels.iter().any(|pixel| (64..192).contains(&pixel[0])), "edges in between");
        assert!(pixels.iter().all(|pixel| pixel[0] == pixel[1] && pixel[1] == pixel[2]), "no colour fringe");
    }
}
