//! The lines an export's review and an import's preview list, each on at most
//! two rows. One too long loses its middle, never where what it opens starts:
//! a link's scheme and host, a share's server. A line is wrapped the first
//! time it is in view, and kept while the review and the width stay the same.

// -- Std Imports --
use std::collections::HashMap;
use std::ops::Range;

// -- Crate Imports --
use super::SettingsView;
use super::control_size::LINE_ROW;
use super::model::SettingsModel;
use super::rows::RowId;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::wrap;

/// The longest text wrapped whole; of a longer one only the ends count.
const WHOLE: usize = 512;
/// The most of a row the words before a target take when it is cut.
const BEFORE_SHARE: f32 = 0.4;
const CUT: char = '\u{2026}';

/// One line, and where in it what it opens or runs stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewLine {
    pub text: String,
    pub target: Range<usize>,
}

impl From<String> for ReviewLine {
    fn from(text: String) -> ReviewLine {
        ReviewLine::of(text, None)
    }
}

impl ReviewLine {
    /// A line whose target is all of it when none is found.
    pub fn of(text: String, target: Option<Range<usize>>) -> ReviewLine {
        let target = target.unwrap_or(0..text.len());
        ReviewLine { text, target }
    }
}

/// The rows of each line seen so far, at one width.
#[derive(Debug, Default)]
pub(super) struct ReviewRows {
    width: f32,
    /// By whether the line is the import's, and its place.
    rows: HashMap<(bool, usize), Vec<String>>,
}

impl ReviewRows {
    pub(super) fn forget(&mut self) {
        self.rows.clear();
    }

    fn of(&mut self, at: (bool, usize), line: &ReviewLine, width: f32, measure: &dyn Fn(&str) -> f32) -> &[String] {
        if self.width != width {
            self.width = width;
            self.rows.clear();
        }
        self.rows.entry(at).or_insert_with(|| rows_of(measure, line, width))
    }
}

/// The lines `id` lists, none for another row.
pub(super) fn review_lines(model: &SettingsModel, id: RowId) -> Option<&[ReviewLine]> {
    match id {
        RowId::ExportLines => Some(model.export_review.as_ref().map_or(&[], |review| &review.lines)),
        RowId::ImportLines => Some(model.import_preview.as_ref().map_or(&[], |preview| &preview.lines)),
        _ => None,
    }
}

impl SettingsView {
    /// The lines of `id` in `bounds` that are in view.
    pub(super) fn draw_review_lines(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        id: RowId,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let viewport = self.regions().viewport;
        let lines = review_lines(&self.model, id).unwrap_or_default();
        for (index, line) in lines.iter().enumerate() {
            let top = bounds.top + index as f32 * LINE_ROW;
            if top + LINE_ROW < viewport.top || top > viewport.bottom {
                continue;
            }
            let measure = |text: &str| context.measure_text(text, TextStyle::Caption).width;
            let rows = self.review_rows.of((id == RowId::ImportLines, index), line, bounds.width(), &measure);
            for (at, text) in rows.iter().enumerate() {
                let top = top + 2.0 + at as f32 * 16.0;
                let row = LogicalRect { top, bottom: top + 18.0, ..bounds };
                context.draw_text(text, TextStyle::Caption, row, palette.text_primary, TextAlignment::Leading)?;
            }
        }
        Ok(())
    }
}

/// `line` on at most two rows no wider than `width`. One too long shows the
/// start of its target on the first row and its end, where a path has its
/// file's name, on the second.
fn rows_of(measure: &dyn Fn(&str) -> f32, line: &ReviewLine, width: f32) -> Vec<String> {
    if line.text.chars().count() <= WHOLE {
        let whole = wrap(measure, &line.text, width);
        if whole.len() <= 2 {
            return whole;
        }
    }
    let (before, target) = line.text.split_at_checked(line.target.start).unwrap_or(("", &line.text));
    let before = match measure(before) <= width * BEFORE_SHARE {
        true => before.to_owned(),
        false => format!("{}{CUT} ", longest(before, |part| measure(&format!("{part}{CUT} ")) <= width * BEFORE_SHARE)),
    };
    let (from, host) = place_of(target.get(..line.target.len()).unwrap_or(target));
    let start = longest(target, |part| measure(&format!("{before}{part}")) <= width);
    let (first, rest) = if start.len() >= host {
        (format!("{before}{start}"), &target[start.len()..])
    } else {
        // The end of a host says whose it is, past any name before an `@`.
        let scheme = &target[..from];
        let end = longest_end(&target[from..host], |part| measure(&format!("{before}{scheme}{CUT}{part}")) <= width);
        (format!("{before}{scheme}{CUT}{end}"), &target[host..])
    };
    let last = match measure(rest) <= width {
        true => rest.to_owned(),
        false => format!("{CUT}{}", longest_end(rest, |part| measure(&format!("{CUT}{part}")) <= width)),
    };
    if last.is_empty() { vec![first] } else { vec![first, last] }
}

/// Where the host of a link starts and ends, or the server and the share of a
/// share's path; both at the start for any other text. What a link writes before
/// an `@` counts with its host, spaces and all.
fn place_of(target: &str) -> (usize, usize) {
    let is_separator = |character: char| matches!(character, '/' | '\\');
    let slashes = |from: usize| from + target[from..].len() - target[from..].trim_start_matches(is_separator).len();
    let scheme = target.find(':').filter(|&at| at > 1 && target[..at].chars().all(|character| character.is_ascii_alphanumeric() || "+-.".contains(character)));
    let (from, parts) = match scheme {
        Some(colon) => (slashes(colon + 1), 1),
        // A share: its server and its name, past a `\\?\UNC\` before them.
        None if slashes(0) > 1 => (slashes(0), if target[slashes(0)..].starts_with(['?', '.']) { 4 } else { 2 }),
        None => return (0, 0),
    };
    let ends = |character: char| is_separator(character) || (scheme.is_some() && matches!(character, '?' | '#'));
    let end = target[from..].match_indices(ends).nth(parts - 1).map_or(target.len(), |(at, _)| from + at);
    (from, end)
}

/// The longest start of `text` that `fits`, a longer one never fitting when a
/// shorter one does not.
fn longest(text: &str, fits: impl Fn(&str) -> bool) -> &str {
    let stops: Vec<usize> = text.char_indices().map(|(at, _)| at).skip(1).chain([text.len()]).take(WHOLE).collect();
    let held = stops.partition_point(|&stop| fits(&text[..stop]));
    held.checked_sub(1).map_or("", |last| &text[..stops[last]])
}

/// The longest end of `text` that `fits`.
fn longest_end(text: &str, fits: impl Fn(&str) -> bool) -> &str {
    let stops: Vec<usize> = text.char_indices().rev().map(|(at, _)| at).take(WHOLE).collect();
    let held = stops.partition_point(|&stop| fits(&text[stop..]));
    held.checked_sub(1).map_or("", |last| &text[stops[last]..])
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::RenderDevice;
    use crate::render::LayerPainter;
    use crate::ui::settings::model::ImportPreview;
    use crate::ui::settings::pages::Page;
    use crate::ui::settings::test_model::model;
    use crate::ui::settings::SettingsPainter;

    fn cut(label: &str, target: &str, width: f32) -> Vec<String> {
        let line = ReviewLine { text: format!("{label}{target}"), target: label.len()..label.len() + target.len() };
        let rows = rows_of(&|text| text.chars().count() as f32, &line, width);
        assert!(rows.len() <= 2 && rows.iter().all(|row| row.chars().count() as f32 <= width), "{rows:?}");
        rows
    }

    #[test]
    fn a_label_or_a_long_middle_never_hides_where_a_link_or_a_share_points() {
        let long = "abcdefgh/".repeat(400);
        let labels = ["", "Docs: ", "https://www.microsoft.com/docs and more words of a label that goes on for long: "];
        for label in labels {
            for middle in [&long[..90], &long[..]] {
                let link = cut(label, &format!("https://evil.example/{middle}https://www.microsoft.com/docs"), 60.0);
                assert!(link[0].contains("https://evil.example/") && link[1].ends_with("microsoft.com/docs"), "{link:?}");
                let share = cut(label, &format!(r"\\evil.example\share\{}tool.exe", middle.replace('/', r"\")), 60.0);
                assert!(share[0].contains(r"\\evil.example\share") && share[1].ends_with("tool.exe"), "{share:?}");
                let path = cut(label, &format!(r"C:\{}evil.exe", middle.replace('/', r"\")), 60.0);
                assert!(path[0].contains(r"C:\abc") && path[1].ends_with("evil.exe"), "{path:?}");
            }
        }
        assert_eq!(cut("Docs: ", "https://a.example/b", 60.0), ["Docs: https://a.example/b"]);
    }

    #[test]
    fn a_host_too_long_for_its_row_keeps_its_end() {
        let host = format!("www.microsoft.com.{}evil.example", "a.".repeat(100));
        for before in ["", "user@"] {
            let rows = cut("Docs: ", &format!("https://{before}{host}/{}end", "b/".repeat(100)), 60.0);
            assert!(rows[0].starts_with("Docs: https://\u{2026}") && rows[0].ends_with("evil.example"), "{rows:?}");
            assert!(rows[1].ends_with("b/end"));
        }
    }

    #[test]
    fn what_a_link_writes_before_its_host_never_hides_it() {
        let words = "account help and sign in ".repeat(40);
        for before in [format!("www.microsoft.com {words}"), format!("a@www.microsoft.com {words}"), "www.microsoft.com ".to_owned()] {
            for label in ["", "Docs: "] {
                let rows = cut(label, &format!("https://{before}@evil.example/{}", "x/".repeat(200)), 60.0);
                assert!(rows[0].contains("https://") && rows[0].contains("@evil.example"), "{rows:?}");
            }
        }
        // What the line says after the link is no part of its host.
        let link = "https://evil.example";
        let line = ReviewLine { text: format!("{link} [here: {}]", "https://www.microsoft.com/ ".repeat(20)), target: 0..link.len() };
        let rows = rows_of(&|text| text.chars().count() as f32, &line, 25.0);
        assert!(rows[0].starts_with(link), "{rows:?}");
    }

    #[test]
    fn a_line_is_wrapped_once_whatever_is_redrawn_and_only_in_view() {
        let (count, wrapped) = (Cell::new(0), Cell::new(0));
        let measure = |text: &str| {
            count.set(count.get() + 1);
            text.chars().count() as f32
        };
        let line = ReviewLine::from("x/".repeat(4_000));
        let mut rows = ReviewRows::default();
        for index in 0..40 {
            rows.of((true, index), &line, 80.0, &measure);
        }
        wrapped.set(count.get());
        assert!(wrapped.get() <= 40 * 60, "{} layouts for 40 lines", wrapped.get());
        for index in 0..40 {
            rows.of((true, index), &line, 80.0, &measure);
        }
        assert_eq!(count.get(), wrapped.get(), "a redraw measures nothing");
        rows.of((true, 0), &line, 90.0, &measure);
        assert!(count.get() > wrapped.get(), "another width does");

        // A preview at a file's limits, drawn and scrolled.
        let device = RenderDevice::new().expect("a render device");
        let mut open = model();
        let lines: Vec<ReviewLine> = (0..5_000).map(|at| ReviewLine::from(format!("{at}: {}", line.text))).collect();
        open.import_preview = Some(ImportPreview { lines, can_import: true, ..ImportPreview::default() });
        let mut view = SettingsView::new(open.clone(), BarStyle::Premium, Catalog::english());
        view.go_to(Page::Setup);
        view.pending_row = Some(RowId::ImportLines);
        let draw = |view: &mut SettingsView| {
            let painted = device.draw_pixels(960, 96, |context| SettingsPainter { view, palette: &Palette::CORRIDOR }.paint_base(context));
            painted.expect("drawn");
        };
        for _ in 0..3 {
            draw(&mut view);
        }
        let held = view.review_rows.rows.len();
        assert!((1..60).contains(&held), "{held} lines wrapped of 5000");
        view.set_model(open.clone());
        assert_eq!(view.review_rows.rows.len(), held, "the same preview keeps its rows");
        open.import_preview = Some(ImportPreview { lines: vec!["Nothing.".to_owned().into()], ..ImportPreview::default() });
        view.set_model(open);
        assert!(view.review_rows.rows.is_empty());
    }
}
