//! The Colour page's state as pure data: one colour with its alpha, and the
//! six rows that write it (HEX, RGB, RGBA, HSL, HSV, CMYK). The row typed in
//! keeps its text exactly as typed; the other five are written from the
//! colour, so nothing is reformatted under the caret. A row that does not
//! read as a colour is refused: it keeps its text, the colour stays as it was
//! and the other rows stay on it. The texts are code in every language, so
//! they are written and read by the same functions Start's colour answers use.

// -- Crate Imports --
use crate::render::theme::{Colour, ColourFormat, OPAQUE, Rgb8, parse_colour};
use crate::ui::controls::TextEdit;

/// The colour the page opens on before an answer hands it one.
const OPENING: Colour = Colour { rgb: Rgb8 { red: 242, green: 140, blue: 40 }, alpha: OPAQUE };

/// One of the page's rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ColourRow {
    Hex,
    Rgb,
    Rgba,
    Hsl,
    Hsv,
    Cmyk,
}

impl ColourRow {
    /// Every row, in the order the page lists them.
    pub(in crate::ui) const ALL: [ColourRow; 6] =
        [ColourRow::Hex, ColourRow::Rgb, ColourRow::Rgba, ColourRow::Hsl, ColourRow::Hsv, ColourRow::Cmyk];

    /// The row's name: code, the same in every language.
    pub(in crate::ui) fn label(self) -> &'static str {
        match self {
            ColourRow::Hex => "HEX",
            ColourRow::Rgb => "RGB",
            ColourRow::Rgba => "RGBA",
            ColourRow::Hsl => "HSL",
            ColourRow::Hsv => "HSV",
            ColourRow::Cmyk => "CMYK",
        }
    }

    /// `colour` written in this row's format.
    fn written(self, colour: Colour) -> String {
        match self {
            ColourRow::Hex => colour.hex_text(),
            ColourRow::Rgb => colour.rgb_text(),
            ColourRow::Rgba => colour.rgba_text(),
            ColourRow::Hsl => colour.hsl_text(),
            ColourRow::Hsv => colour.hsv_text(),
            ColourRow::Cmyk => colour.cmyk_text(),
        }
    }

    /// The format a text in this row is written in.
    fn format(self) -> ColourFormat {
        match self {
            ColourRow::Hex => ColourFormat::Hex,
            ColourRow::Rgb | ColourRow::Rgba => ColourFormat::Rgb,
            ColourRow::Hsl => ColourFormat::Hsl,
            ColourRow::Hsv => ColourFormat::Hsv,
            ColourRow::Cmyk => ColourFormat::Cmyk,
        }
    }

    /// The function a bare list of numbers is the arguments of in this row.
    fn function(self) -> &'static str {
        match self {
            ColourRow::Hex => "#",
            ColourRow::Rgb | ColourRow::Rgba => "rgb",
            ColourRow::Hsl => "hsl",
            ColourRow::Hsv => "hsv",
            ColourRow::Cmyk => "cmyk",
        }
    }
}

/// The colour `text` writes in `row`: any of the formats in full, or the
/// row's own with its function or `#` left off (`fff`, `242, 140, 40`).
fn read_row(row: ColourRow, text: &str) -> Option<Colour> {
    let text = text.trim();
    let full = match (text.starts_with('#') || text.contains('('), row) {
        (true, _) => text.to_owned(),
        (false, ColourRow::Hex) => format!("#{text}"),
        (false, row) => format!("{}({text})", row.function()),
    };
    parse_colour(&full).map(|parsed| parsed.colour)
}

/// The Colour page's state.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui) struct ColourModel {
    colour: Colour,
    rows: [TextEdit; 6],
    /// The row refused, if one is: its text does not read as a colour.
    refused: Option<usize>,
}

impl Default for ColourModel {
    fn default() -> ColourModel {
        ColourModel::showing(OPENING)
    }
}

impl ColourModel {
    /// The page showing `colour`, every row written from it.
    pub(in crate::ui) fn showing(colour: Colour) -> ColourModel {
        ColourModel { colour, rows: ColourRow::ALL.map(|row| TextEdit::with_text(&row.written(colour))), refused: None }
    }

    pub(in crate::ui) fn colour(&self) -> Colour {
        self.colour
    }

    pub(in crate::ui) fn row(&self, at: usize) -> &TextEdit {
        &self.rows[at]
    }

    /// Whether row `at` is the one refused.
    pub(in crate::ui) fn is_refused(&self, at: usize) -> bool {
        self.refused == Some(at)
    }

    /// Edit row `at` with `apply`. When its text changes it is read: a colour
    /// replaces the one shown and the other rows follow it, a text that is no
    /// colour refuses the row and leaves the rest. Reports whether anything
    /// the row draws changed.
    pub(in crate::ui) fn edit(&mut self, at: usize, apply: impl FnOnce(&mut TextEdit) -> bool) -> bool {
        let before = self.rows[at].text().to_owned();
        let changed = apply(&mut self.rows[at]);
        if self.rows[at].text() == before {
            return changed;
        }
        match read_row(ColourRow::ALL[at], self.rows[at].text()) {
            Some(colour) => {
                self.colour = colour;
                self.refused = None;
            }
            None => self.refused = Some(at),
        }
        for (other, row) in ColourRow::ALL.into_iter().enumerate().filter(|(other, _)| *other != at) {
            let written = row.written(self.colour);
            if self.rows[other].text() != written {
                self.rows[other] = TextEdit::with_text(&written);
            }
        }
        changed
    }

    /// The code row `at` copies: its text as shown when that is a full code
    /// in the row's own format, else its format written from the colour shown
    /// (`fff` copies `#FFFFFF`). `None` while the row is refused.
    pub(in crate::ui) fn code(&self, at: usize) -> Option<String> {
        if self.is_refused(at) {
            return None;
        }
        let row = ColourRow::ALL[at];
        let shown = self.rows[at].text().trim();
        let digits = shown.strip_prefix('#').map_or(0, str::len);
        let full = match row {
            ColourRow::Hex => digits == 6 || digits == 8,
            _ => shown.contains('('),
        };
        let own = parse_colour(shown).is_some_and(|parsed| parsed.format == row.format());
        Some(if full && own { shown.to_owned() } else { row.written(self.colour) })
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ColourModel, OPENING};
    use crate::render::theme::{Colour, OPAQUE, Rgb8};

    fn typed(model: &mut ColourModel, at: usize, text: &str) {
        model.edit(at, |edit| edit.select_all());
        model.edit(at, |edit| edit.insert(text));
    }

    fn texts(model: &ColourModel) -> Vec<String> {
        (0..6).map(|at| model.row(at).text().to_owned()).collect()
    }

    #[test]
    fn the_page_opens_on_the_start_orange_written_as_start_writes_it() {
        let model = ColourModel::default();
        assert_eq!(texts(&model), ["#F28C28", "rgb(242, 140, 40)", "rgba(242, 140, 40, 1)", "hsl(30, 89%, 55%)", "hsv(30, 83%, 95%)", "cmyk(0%, 42%, 83%, 5%)"]);
        assert_eq!(model.code(0).as_deref(), Some("#F28C28"));
        assert_eq!(model.colour(), OPENING);
    }

    #[test]
    fn the_row_typed_in_keeps_its_text_and_the_others_follow() {
        let mut model = ColourModel::default();
        typed(&mut model, 0, "fff");
        assert_eq!(model.row(0).text(), "fff", "never reformatted under the caret");
        assert_eq!(model.row(1).text(), "rgb(255, 255, 255)");
        assert_eq!(model.code(0).as_deref(), Some("#FFFFFF"), "copy is the code, not the shorthand");
        typed(&mut model, 1, "0, 0, 255");
        assert_eq!(model.row(1).text(), "0, 0, 255");
        assert_eq!(model.row(0).text(), "#0000FF", "the row left behind is written again");
        assert_eq!(model.code(1).as_deref(), Some("rgb(0, 0, 255)"));
    }

    #[test]
    fn a_row_copies_its_full_code_as_shown_and_the_normalised_code_for_a_shorthand() {
        let mut model = ColourModel::default();
        for (at, typed_text, copied) in [
            (3, "hsl(200, 3%, 2%)", "hsl(200, 3%, 2%)"),
            (5, "cmyk(10%, 0%, 0%, 100%)", "cmyk(10%, 0%, 0%, 100%)"),
            (0, "#ffffff80", "#ffffff80"),
            (0, "fff", "#FFFFFF"),
            (0, "#fff", "#FFFFFF"),
            (1, "255, 255, 255", "rgb(255, 255, 255)"),
            (1, "rgb(255,255,255)", "rgb(255,255,255)"),
            (1, "#fff", "rgb(255, 255, 255)"),
            (3, "hsl(0, 0%, 100%)", "hsl(0, 0%, 100%)"),
        ] {
            typed(&mut model, at, typed_text);
            assert_eq!(model.code(at).as_deref(), Some(copied), "row {at} typed {typed_text}");
        }
    }

    #[test]
    fn every_accepted_form_reads_in_every_row() {
        for (at, text, expected) in [
            (0, "#fff", Rgb8::new(255, 255, 255)),
            (0, "fff", Rgb8::new(255, 255, 255)),
            (0, "F28C28", Rgb8::new(242, 140, 40)),
            (1, "rgb(242, 140, 40)", Rgb8::new(242, 140, 40)),
            (1, "242, 140, 40", Rgb8::new(242, 140, 40)),
            (1, "242 140 40", Rgb8::new(242, 140, 40)),
            (2, "10, 20, 30, 0.5", Rgb8::new(10, 20, 30)),
            (3, "hsl(0, 100%, 50%)", Rgb8::new(255, 0, 0)),
            (3, "120, 100%, 25%", Rgb8::new(0, 128, 0)),
            (4, "240, 100%, 100%", Rgb8::new(0, 0, 255)),
            (5, "0%, 100%, 100%, 0%", Rgb8::new(255, 0, 0)),
        ] {
            let mut model = ColourModel::default();
            typed(&mut model, at, text);
            assert!(!model.is_refused(at), "{text}");
            assert_eq!(model.colour().rgb, expected, "{text} in row {at}");
        }
        let mut model = ColourModel::default();
        typed(&mut model, 0, "#ffffff80");
        assert_eq!(model.colour(), Colour { rgb: Rgb8::new(255, 255, 255), alpha: 0x80 });
        assert_eq!(model.row(2).text(), "rgba(255, 255, 255, 0.5)", "alpha is a point decimal in any language");
        assert_eq!(model.row(4).text(), "hsv(0, 0%, 100%)", "HSV has no alpha form");
    }

    #[test]
    fn a_text_that_is_no_colour_refuses_its_row_and_leaves_the_rest_on_the_last_colour() {
        let mut model = ColourModel::default();
        typed(&mut model, 1, "rgb(300, 12, x)");
        assert!(model.is_refused(1));
        assert_eq!(model.row(1).text(), "rgb(300, 12, x)", "its text stays");
        assert_eq!(model.code(1), None, "nothing to copy");
        assert_eq!(model.row(0).text(), "#F28C28", "the others stay on the last good colour");
        typed(&mut model, 1, "rgb(1, 2, 3)");
        assert!(!model.is_refused(1));
        for text in ["#12", "#gggggg", "rgb(256, 0, 0)", "hsl(1, 101%, 5%)"] {
            typed(&mut model, 0, text);
            assert!(model.is_refused(0), "{text:?}");
        }
        typed(&mut model, 0, "#fff");
        model.edit(0, |edit| edit.select_all());
        model.edit(0, |edit| edit.backspace());
        assert!(model.is_refused(0), "an empty row is no colour");
    }

    #[test]
    fn hsl_to_hex_and_back_drifts_by_one_step_at_most() {
        // The rows are whole-number texts of an 8-bit colour: a round trip lands within a step.
        let mut model = ColourModel::default();
        typed(&mut model, 3, "hsl(200, 50%, 40%)");
        let hex = model.row(0).text().to_owned();
        let mut other = ColourModel::default();
        typed(&mut other, 0, &hex);
        let back = other.row(3).text().to_owned();
        assert_eq!(back, "hsl(200, 50%, 40%)", "the text that read as a colour writes back as itself");
        let distance = |left: Rgb8, right: Rgb8| {
            [left.red.abs_diff(right.red), left.green.abs_diff(right.green), left.blue.abs_diff(right.blue)].into_iter().max()
        };
        assert_eq!(distance(model.colour().rgb, other.colour().rgb), Some(0));
        let mut drifted = ColourModel::showing(Colour { rgb: Rgb8::new(41, 99, 163), alpha: OPAQUE });
        let hsl = drifted.row(3).text().to_owned();
        typed(&mut drifted, 3, &hsl);
        assert!(distance(Rgb8::new(41, 99, 163), drifted.colour().rgb).is_some_and(|step| step <= 2), "one step of HSL's");
    }
}
