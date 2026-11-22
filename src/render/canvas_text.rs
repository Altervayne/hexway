//! Text at a size of its own, for the marks of a document: lines that break
//! where the text breaks them and, given a width, wrap at it too; the caret's
//! place before any character, the character under a point and the washes of
//! a selection, for a text box; a layout kept for a canvas to draw again;
//! and drawing with grayscale antialiasing, since an exported image cannot
//! hold ClearType and the canvas shows what the file will hold. The formats
//! are kept in `sized_formats`, and the lines and caret places a layout holds
//! are read in `laid_lines`.

// -- Windows Imports --
use windows::Win32::Graphics::Direct2D::{D2D1_DRAW_TEXT_OPTIONS_NO_SNAP, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE};
use windows::Win32::Graphics::DirectWrite::{DWRITE_HIT_TEST_METRICS, DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_WRAP, IDWriteTextLayout};
use windows::core::BOOL;
use windows_numerics::Vector2;

// -- Crate Imports --
use super::Error;
use super::color::Color;
use super::geometry::{LogicalPoint, LogicalRect, LogicalSize};
use super::laid_lines::{caret_x, character_index, cluster_places, laid_lines, snapped};
use super::render_context::RenderContext;
use super::text::{MeasureContext, TextCore, text_error};

/// The height of a line of sized text, in sizes.
pub(super) const LINE_BOX: f32 = 1.25;
/// The sizes a format is made at: a size outside is held to them.
pub(super) const SMALLEST: f32 = 1.0;
pub(super) const LARGEST: f32 = 4096.0;
/// The width a character takes when measuring fails, in sizes.
const FALLBACK_SHARE: f32 = 0.5;

/// A run of text at a size of its own, in the units it is drawn in. Its
/// lines break at each `\n`, and wrap at `wrap` when it has one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizedText<'a> {
    pub text: &'a str,
    pub size: f32,
    pub semibold: bool,
    pub wrap: Option<f32>,
}

impl SizedText<'_> {
    /// The height of each line.
    pub fn line_height(&self) -> f32 {
        self.size.clamp(SMALLEST, LARGEST) * LINE_BOX
    }

    /// How many lines its breaks make: one more than its breaks.
    pub fn lines(&self) -> usize {
        self.text.matches('\n').count() + 1
    }
}

/// Sized text laid out once, for a canvas to draw frame after frame without
/// laying it out again, and its extent: the widest line's width, or the wrap
/// width, and the lines' height.
#[derive(Clone, Debug, PartialEq)]
pub struct SizedLayout {
    layout: IDWriteTextLayout,
    pub extent: LogicalSize,
}

// ##########
// # Layout #
// ##########

impl TextCore {
    /// A transient layout of `sized`, unbounded unless it wraps.
    fn sized_layout(&self, sized: SizedText<'_>) -> Result<IDWriteTextLayout, Error> {
        let format = self.sized.format(&self.factory, sized.size, sized.semibold)?;
        let encoded: Vec<u16> = sized.text.encode_utf16().collect();
        let width = sized.wrap.map_or(f32::MAX, |wrap| wrap.max(0.0));
        // SAFETY: a valid format; `encoded` outlives the call.
        let layout = unsafe { self.factory.CreateTextLayout(&encoded, &format, width, f32::MAX) }.map_err(text_error)?;
        if sized.wrap.is_some() {
            // SAFETY: configures the layout just made; the shared format stays unwrapped.
            unsafe { layout.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP) }.map_err(text_error)?;
        }
        Ok(layout)
    }

    /// `sized` laid out and measured, kept to draw again.
    fn kept_layout(&self, sized: SizedText<'_>) -> Result<SizedLayout, Error> {
        let layout = self.sized_layout(sized)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: a valid layout writes its metrics into `metrics`.
        unsafe { layout.GetMetrics(&mut metrics) }.map_err(text_error)?;
        let lines = laid_lines(&layout, sized.text, &cluster_places(&layout, sized.text)?)?.len();
        let width = sized.wrap.unwrap_or(metrics.widthIncludingTrailingWhitespace);
        Ok(SizedLayout { layout, extent: LogicalSize { width, height: lines as f32 * sized.line_height() } })
    }

    fn sized_caret(&self, sized: SizedText<'_>, index: usize) -> Result<LogicalRect, Error> {
        let layout = self.sized_layout(sized)?;
        let places = cluster_places(&layout, sized.text)?;
        let lines = laid_lines(&layout, sized.text, &places)?;
        let index = snapped(&places, index);
        let line = lines.iter().position(|line| (line.start..=line.last).contains(&index)).unwrap_or(lines.len() - 1);
        let (x, top) = (caret_x(&layout, sized.text, index, lines[line].start)?, line as f32 * sized.line_height());
        Ok(LogicalRect { left: x, top, right: x, bottom: top + sized.line_height() })
    }

    fn sized_hit(&self, sized: SizedText<'_>, at: LogicalPoint) -> Result<usize, Error> {
        let line_height = sized.line_height();
        let layout = self.sized_layout(sized)?;
        let places = cluster_places(&layout, sized.text)?;
        let lines = laid_lines(&layout, sized.text, &places)?;
        let line = ((at.y / line_height).floor().max(0.0) as usize).min(lines.len() - 1);
        let (mut trailing, mut inside, mut metrics) = (BOOL::default(), BOOL::default(), DWRITE_HIT_TEST_METRICS::default());
        let y = (line as f32 + 0.5) * line_height;
        // SAFETY: a valid layout writes the cluster under the point.
        unsafe { layout.HitTestPoint(at.x, y, &mut trailing, &mut inside, &mut metrics) }.map_err(text_error)?;
        let offset = metrics.textPosition + if trailing.as_bool() { metrics.length } else { 0 };
        Ok(snapped(&places, character_index(sized.text, offset).clamp(lines[line].start, lines[line].last)))
    }

    fn sized_washes(&self, sized: SizedText<'_>, (from, to): (usize, usize), share: f32) -> Result<Vec<LogicalRect>, Error> {
        let layout = self.sized_layout(sized)?;
        let mut washes = Vec::new();
        for (index, line) in laid_lines(&layout, sized.text, &cluster_places(&layout, sized.text)?)?.iter().enumerate() {
            if from >= to || from > line.last || to <= line.start {
                continue;
            }
            let left = caret_x(&layout, sized.text, from.max(line.start), line.start)?;
            // A wrapped line's last character ends at its right; a selected break shows past it.
            let right = match to > line.last {
                true if line.wrapped => caret_x(&layout, sized.text, line.last + 1, line.start)?,
                true => caret_x(&layout, sized.text, line.last, line.start)? + sized.size * share,
                false => caret_x(&layout, sized.text, to, line.start)?,
            };
            let top = index as f32 * sized.line_height();
            washes.push(LogicalRect { left, top, right, bottom: top + sized.line_height() });
        }
        Ok(washes)
    }
}

// ################
// # Measurements #
// ################

impl MeasureContext<'_> {
    /// The width of the widest line of `sized`, or its wrap width, and the
    /// height of its lines. A failure measures half a size a character of the
    /// longest line, at least one, so a box round it never closes up.
    pub fn sized_extent(&self, sized: SizedText<'_>) -> LogicalSize {
        self.text_core.kept_layout(sized).map(|kept| kept.extent).unwrap_or_else(|_| {
            let longest = sized.text.split('\n').map(|line| line.chars().count()).max().unwrap_or(0);
            let width = sized.wrap.unwrap_or(longest.max(1) as f32 * sized.size * FALLBACK_SHARE);
            LogicalSize { width, height: sized.lines() as f32 * sized.line_height() }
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

    /// The washes of the characters `from..to` of `sized`, one a line, from
    /// the text's top-left; a selected break shows `share` sizes past its
    /// line's end. A failure shows none.
    pub fn sized_washes(&self, sized: SizedText<'_>, selected: (usize, usize), share: f32) -> Vec<LogicalRect> {
        self.text_core.sized_washes(sized, selected, share).unwrap_or_default()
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
    use super::SizedText;
    use crate::render::laid_lines::{character_index, utf16_offset};
    use crate::render::{Color, LogicalPoint, LogicalRect, RenderDevice};

    fn sized(text: &str) -> SizedText<'_> {
        SizedText { text, size: 20.0, semibold: true, wrap: None }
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
        assert_eq!(measure.sized_extent(sized("a\n")).height, 50.0, "a break at the end opens an empty line");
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
    fn a_wrapped_text_breaks_at_its_width_and_its_carets_and_washes_follow_the_lines() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        let words = "one two three four five six";
        let single = measure.sized_extent(sized(words));
        let wrapped = SizedText { wrap: Some(single.width / 2.0), ..sized(words) };
        let extent = measure.sized_extent(wrapped);
        assert_eq!(extent.width, single.width / 2.0, "as wide as it wraps");
        assert!(extent.height >= 50.0 && extent.height % 25.0 == 0.0, "two lines or more, each a line box: {}", extent.height);
        let count = words.chars().count();
        for index in 0..=count {
            let caret = measure.sized_caret(wrapped, index);
            assert!(caret.left <= single.width / 2.0 + 1.0, "caret {index} inside the width: {caret:?}");
            let middle = LogicalPoint { x: caret.left, y: (caret.top + caret.bottom) / 2.0 };
            assert_eq!(measure.sized_hit(wrapped, middle), index, "caret {index} at {caret:?}");
        }
        let washes = measure.sized_washes(wrapped, (0, count), 0.3);
        assert_eq!(washes.len() as f32 * 25.0, extent.height, "a wash a line");
        let broken = measure.sized_washes(sized("ab\ncd"), (1, 4), 0.3);
        assert_eq!(broken.len(), 2);
        assert!(broken[0].right > measure.sized_caret(sized("ab\ncd"), 2).left, "the selected break shows past its line");
    }

    #[test]
    fn every_point_on_a_wrapped_text_of_clusters_hits_a_cluster_boundary() {
        let device = RenderDevice::new().expect("a render device");
        let measure = device.text_core().measure_context();
        // An emoji with a skin tone, a flag and a letter with a combining accent, each two characters.
        let clusters = ["a", "\u{1F44D}\u{1F3FD}", "\u{1F1EB}\u{1F1F7}", "e\u{301}", " ", "\u{1F44D}\u{1F3FD}", "e\u{301}", "\u{1F1EB}\u{1F1F7}", "b"];
        let text: String = clusters.concat();
        let boundaries: Vec<usize> = clusters
            .iter()
            .scan(0, |reached, cluster| {
                *reached += cluster.chars().count();
                Some(*reached)
            })
            .chain([0])
            .collect();
        let wrapped = SizedText { wrap: Some(50.0), ..sized(&text) };
        let extent = measure.sized_extent(wrapped);
        assert!(extent.height >= 50.0, "it wraps: {}", extent.height);
        for row in 0..(extent.height / 5.0) as usize {
            for column in -2..=14 {
                let at = LogicalPoint { x: column as f32 * 5.0, y: row as f32 * 5.0 + 1.0 };
                let hit = measure.sized_hit(wrapped, at);
                assert!(boundaries.contains(&hit), "{at:?} hit {hit}, inside a cluster");
            }
        }
        let inside = measure.sized_caret(wrapped, 2);
        assert_eq!(inside, measure.sized_caret(wrapped, 1), "a caret inside a cluster stands before it");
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
