//! What Hexspan's labels read: the reading in the chosen unit, large, with
//! the unit's symbol; on a scaled screen the other pixel unit on a second
//! line with the screen's scale; and a slanted line's extents last. Figures
//! are code in every language but for the decimal mark, which follows it;
//! the unit symbols are the same everywhere.

// -- Crate Imports --
use crate::locale::Catalog;
use crate::render::theme::InstrumentPalette;
use crate::screen_tools::{Reading, Unit, in_unit, number_text, scale_percent};
use crate::ui::copy::SPAN_AT_SCALE;
use crate::ui::instruments::readout::{ReadoutLines, ReadoutRun};

/// The units' symbols.
const SCREEN_PIXELS: &str = "px";
const SCALED_PIXELS: &str = "DIP";

pub(super) fn symbol(unit: Unit) -> &'static str {
    match unit {
        Unit::ScreenPixels => SCREEN_PIXELS,
        Unit::ScaledPixels => SCALED_PIXELS,
    }
}

fn run(text: String, strong: bool, ink: crate::render::Color) -> ReadoutRun {
    ReadoutRun { text, strong, ink }
}

/// `reading`, taken on a screen of `dpi`, in `unit`, as the language
/// writes it.
fn figures(reading: Reading, unit: Unit, dpi: u32, mark: char) -> String {
    let number = |pixels: f64| number_text(in_unit(pixels, unit, dpi), reading.decimals(), mark);
    match reading {
        Reading::Size { width, height } => format!("{} x {}", number(f64::from(width)), number(f64::from(height))),
        Reading::Length { pixels, .. } => number(pixels),
    }
}

/// The label's lines for `reading` on a screen of `dpi`, with a slanted
/// line's `extents` across and down.
pub(super) fn reading_lines(
    (reading, unit, dpi): (Reading, Unit, u32),
    extents: Option<(u32, u32)>,
    catalog: &Catalog,
    palette: &InstrumentPalette,
) -> ReadoutLines {
    let mark = catalog.decimal();
    let mut lines = vec![vec![
        run(figures(reading, unit, dpi, mark), true, palette.text_primary),
        run(format!(" {}", symbol(unit)), false, palette.text_secondary),
    ]];
    let percent = scale_percent(dpi);
    if percent != 100 {
        let other = match unit {
            Unit::ScreenPixels => figures(reading, Unit::ScaledPixels, dpi, mark),
            Unit::ScaledPixels => format!("{} {SCREEN_PIXELS}", figures(reading, Unit::ScreenPixels, dpi, mark)),
        };
        let line = catalog.fill(SPAN_AT_SCALE, [&other, &percent.to_string()]);
        lines.push(vec![run(line, false, palette.text_tertiary)]);
    }
    if let Some((across, down)) = extents {
        lines.push(vec![run(format!("{across} x {down}"), false, palette.text_tertiary)]);
    }
    lines
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::reading_lines;
    use crate::locale::Catalog;
    use crate::render::theme::{InstrumentPalette, Palette};
    use crate::screen_tools::{Reading, Unit};
    use crate::ui::instruments::readout::ReadoutLines;

    fn texts(lines: &ReadoutLines) -> Vec<String> {
        lines.iter().map(|line| line.iter().map(|run| run.text.as_str()).collect()).collect()
    }

    const SWATCH: Reading = Reading::Size { width: 300, height: 120 };

    #[test]
    fn a_scaled_screen_reads_both_units_and_an_unscaled_one_only_the_chosen() {
        let english = Catalog::english();
        let palette = InstrumentPalette::new(Palette::CORRIDOR);
        let read = |unit, dpi| texts(&reading_lines((SWATCH, unit, dpi), None, english, &palette));
        assert_eq!(read(Unit::ScreenPixels, 144), ["300 x 120 px", "200 x 80 at 150 %"]);
        assert_eq!(read(Unit::ScaledPixels, 144), ["200 x 80 DIP", "300 x 120 px at 150 %"]);
        assert_eq!(read(Unit::ScreenPixels, 96), ["300 x 120 px"], "equal at 100 percent: one line");
    }

    #[test]
    fn french_writes_its_decimal_comma_and_a_slanted_line_adds_its_extents() {
        let french = Catalog::bundled("fr").expect("French is bundled");
        let palette = InstrumentPalette::new(Palette::CORRIDOR);
        let line = Reading::Length { pixels: 301.0, straight: true };
        let read = texts(&reading_lines((line, Unit::ScaledPixels, 120), None, french, &palette));
        assert_eq!(read[0], "240,8 DIP");
        assert!(read[1].starts_with("301 px "), "{}", read[1]);
        let slanted = Reading::Length { pixels: 500.0, straight: false };
        let read = texts(&reading_lines((slanted, Unit::ScreenPixels, 96), Some((401, 301)), Catalog::english(), &palette));
        assert_eq!(read, ["500.0 px", "401 x 301"]);
    }
}
