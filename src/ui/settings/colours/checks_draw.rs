//! The checks, drawn: each rule the colours must keep, measured on the
//! palette previewed (a held slider's draft included), with whether it
//! passes. The active line never fails: it moves to the secondary text.
//! The paused call's two checks never refuse an accent either.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::copy;
use crate::render::theme::{CheckKind, Palette, check_theme};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};

/// One check's line.
const CHECK_LINE: f32 = 28.0;
/// The rule's name, then its measured value.
const NAME_WIDTH: f32 = 220.0;
const VALUE_WIDTH: f32 = 64.0;

/// The checks' whole height: a line per rule.
pub(super) const CHECKS_HEIGHT: f32 = CHECK_LINE * copy::CHECK_NAMES.len() as f32;

impl SettingsView {
    /// Draw the checks in `bounds`.
    pub(super) fn draw_checks(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
    ) -> Result<(), RenderError> {
        let checks = check_theme(&self.previewed_palette(palette));
        for (index, (check, name)) in checks.checks.iter().zip(copy::CHECK_NAMES).enumerate() {
            let top = bounds.top + index as f32 * CHECK_LINE;
            let line = LogicalRect {
                top,
                bottom: top + CHECK_LINE,
                ..bounds
            };
            context.draw_text(
                self.catalog.text(name),
                TextStyle::Body,
                LogicalRect {
                    right: line.left + NAME_WIDTH,
                    ..line
                },
                palette.text_primary,
                TextAlignment::Leading,
            )?;
            let measured = match check.kind {
                CheckKind::AccentVersusAlert | CheckKind::PausedVersusAccent => {
                    let degrees = format!("{}", check.measured.round() as i32);
                    self.catalog.fill(copy::CHECK_DEGREES, [&degrees])
                }
                CheckKind::ActiveLineVersusAccent => {
                    let points = format!("{}", (check.measured * 100.0).round() as i32);
                    self.catalog.fill(copy::CHECK_POINTS, [&points])
                }
                _ => {
                    let ratio = self.catalog.decimal_text(&format!("{:.1}", check.measured));
                    self.catalog.fill(copy::CHECK_RATIO, [&ratio])
                }
            };
            let value = LogicalRect {
                left: line.left + NAME_WIDTH,
                right: line.left + NAME_WIDTH + VALUE_WIDTH,
                ..line
            };
            context.draw_text(
                &measured,
                TextStyle::BarValue,
                value,
                palette.text_secondary,
                TextAlignment::Trailing,
            )?;
            let (word, colour) = match (check.passes, check.kind) {
                (true, _) => (copy::CHECK_PASS, palette.text_secondary),
                (false, CheckKind::ActiveLineVersusAccent) => (copy::CHECK_MOVED, palette.text_secondary),
                (false, _) => (copy::CHECK_FAIL, palette.status_critical),
            };
            let verdict = LogicalRect {
                left: value.right + 16.0,
                ..line
            };
            context.draw_text(
                self.catalog.text(word),
                TextStyle::Caption,
                verdict,
                colour,
                TextAlignment::Leading,
            )?;
        }
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::super::copy;
    use crate::render::theme::{Palette, check_theme};

    #[test]
    fn every_check_the_guards_measure_has_its_name_on_the_page() {
        assert_eq!(copy::CHECK_NAMES.len(), check_theme(&Palette::CORRIDOR).checks.len());
    }
}
