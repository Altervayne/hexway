//! A tip with the keys of what it names: its words as every tip has them,
//! and under them the chord as chips. The panel grows by the chord's row and
//! is at least as wide as the chord.

// -- Crate Imports --
use super::{CARD_MARGIN, HoverCardLayout, LINE_HEIGHT, paint_card_at};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalSize, RenderContext, TextStyle,
};
use crate::ui::controls::{ChipLook, chip_chord, chord_width};
use crate::ui::copy::KeyPart;

/// The room above a chord's chips, and the row it takes with them.
const CHORD_GAP: f32 = 6.0;
const CHORD_ROW: f32 = CHORD_GAP + 16.0;

/// `layout` with a row for `chord` under its lines; unchanged for no chord.
pub fn with_chord_row(
    layout: HoverCardLayout,
    chord: &[KeyPart],
    measure: &dyn Fn(&str, TextStyle) -> f32,
) -> HoverCardLayout {
    if chord.is_empty() {
        return layout;
    }
    let (across, _) = layout.padding();
    let height = layout.size.height + CHORD_ROW;
    // Never narrower than tall, now the chord's row is counted.
    let width = layout.size.width.max(chord_width(chord, measure).ceil() + across * 2.0).max(height);
    let size = LogicalSize { width, height };
    HoverCardLayout { size, ..layout }
}

/// Draws a laid-out tip and its chord.
pub struct ChordTipPainter<'a> {
    pub layout: &'a HoverCardLayout,
    pub chord: &'a [KeyPart],
    pub style: BarStyle,
    pub palette: &'a Palette,
}

impl LayerPainter for ChordTipPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let origin = LogicalPoint { x: CARD_MARGIN, y: CARD_MARGIN };
        paint_card_at(context, (self.layout, self.style, self.palette), origin)?;
        if self.chord.is_empty() {
            return Ok(());
        }
        let (across, down) = self.layout.padding();
        let lines_end = origin.y + down + self.layout.lines.len() as f32 * LINE_HEIGHT;
        let middle = lines_end + CHORD_GAP + 8.0;
        chip_chord(context, (self.palette, self.style), self.chord, (origin.x + across, middle), ChipLook::LIST)?;
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene { layers: Vec::new() }
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CHORD_ROW, with_chord_row};
    use crate::render::TextStyle;
    use crate::ui::copy::KeyPart;
    use crate::ui::hover_card::CardContent;

    fn measure(text: &str, _: TextStyle) -> f32 {
        text.chars().count() as f32 * 6.0
    }

    fn part(text: &str) -> KeyPart {
        KeyPart { text: text.to_owned(), pointer: None }
    }

    #[test]
    fn a_chord_adds_its_row_and_widens_a_narrow_tip_and_no_chord_changes_nothing() {
        let tip = CardContent { title: None, lines: vec!["Snap".to_owned()] };
        let plain = tip.layout(&measure, 0.0);
        assert_eq!(with_chord_row(plain.clone(), &[], &measure), plain);
        let chord = [part("Shift"), part("Arrows"), part("Enter")];
        let with = with_chord_row(plain.clone(), &chord, &measure);
        assert_eq!(with.size.height, plain.size.height + CHORD_ROW);
        assert!(with.size.width > plain.size.width, "the chord is wider than the word");
        assert_eq!(with.lines, plain.lines);
    }

    #[test]
    fn a_short_tip_with_a_one_key_chord_is_never_narrower_than_tall() {
        let plain = CardContent { title: None, lines: vec!["Hi".to_owned()] }.layout(&measure, 0.0);
        let with = with_chord_row(plain.clone(), &[part("A")], &measure);
        assert_eq!(with.size.height, plain.size.height + CHORD_ROW);
        assert!(with.size.width >= with.size.height, "{:?}", with.size);
    }
}
