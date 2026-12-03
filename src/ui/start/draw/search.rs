//! The search row, across the grid column: the glyph (a magnifier, or the
//! console's prompt; the person's avatar in its place when the account sits
//! in search, where the empty row greets by first name), the query or its
//! placeholder, the selection behind selected text, the "Esc" keycap while
//! results show, and the divider under it. While the account's name is typed
//! in the row, the query waits and the divider is the accent's. The caret is
//! a layer; its place is measured here, and where the query's characters fell
//! is kept for the pointer.

// -- Crate Imports --
use crate::config::{AccountLayout, BarStyle};
use crate::render::theme::Palette;
use crate::render::{
    Color, Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::{FieldLayout, draw_keycap, slid};
use crate::ui::copy::KEY_ESCAPE;
use crate::ui::glyphs::glyph_set;
use crate::ui::start::{Start, Target};
use crate::ui::start::geometry::{SEARCH_HEIGHT, SIDE_INSET};
use crate::ui::start::start_copy::{SEARCH_GREETING, SEARCH_PLACEHOLDER};
use crate::ui::widgets::{avatar_box, draw_avatar};

const GLYPH_SIZE: f32 = 20.0;
/// How far the avatar's pressed plate and focus ring stand off its edge.
const PLATE_MARGIN: f32 = 4.0;
const QUERY_LEFT: f32 = 48.0;
const CARET_GAP: f32 = 1.0;

impl Start {
    pub(super) fn draw_search_row(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let column = self.geometry().column;
        let query_left = column.left + QUERY_LEFT;
        let middle = SEARCH_HEIGHT / 2.0;
        let glyph_box = LogicalRect {
            left: column.left + SIDE_INSET,
            top: middle - GLYPH_SIZE / 2.0,
            right: column.left + SIDE_INSET + GLYPH_SIZE,
            bottom: middle + GLYPH_SIZE / 2.0,
        };
        // In search the person's avatar takes the glyph's place.
        let in_search = self.account.layout == AccountLayout::InSearch;
        if in_search {
            self.draw_search_avatar(context, palette)?;
        } else {
            match self.style {
                BarStyle::Premium => context.stroke_glyph(
                    &glyph_set::SEARCH,
                    glyph_box,
                    palette.text_secondary,
                    GlyphFinish::Round,
                )?,
                BarStyle::Console => context.stroke_glyph(
                    &glyph_set::PROMPT,
                    glyph_box,
                    palette.accent,
                    GlyphFinish::Square,
                )?,
            }
        }
        // While the name is typed here the query waits: only the divider,
        // in the accent, shows the row is the field.
        if self.renaming_in_search() {
            self.motion.caret_rect = None;
            self.fields.query = None;
            return self.draw_search_divider(context, palette.accent);
        }

        let right_slot = if self.in_results() {
            let keycap = draw_keycap(
                context,
                palette,
                self.style,
                self.text(KEY_ESCAPE),
                column.right - SIDE_INSET,
                middle,
                true,
            )?;
            keycap.left - 12.0
        } else {
            column.right - SIDE_INSET
        };
        let row = LogicalRect {
            left: query_left,
            top: 0.0,
            right: right_slot,
            bottom: SEARCH_HEIGHT,
        };
        let query = self.query.text().to_owned();
        let stops = context.caret_stops(&query, TextStyle::Search);
        // The query slides only as far as keeps the caret in view, never
        // cut short with an ellipsis.
        let text_width = stops.last().copied().unwrap_or_default();
        let room = row.width() - caret_width(self.style) - CARET_GAP;
        let kept = self.fields.query.as_ref().map_or(0.0, FieldLayout::shift);
        let caret_at = stops.get(self.query.caret()).copied().unwrap_or(text_width);
        let shift = slid(kept, caret_at, text_width, room);
        let layout = FieldLayout::new(row, query_left - shift, &stops);
        if query.is_empty() {
            let after_caret = LogicalRect {
                left: query_left + caret_width(self.style) + CARET_GAP * 2.0,
                ..row
            };
            let words = match first_name(self.account.view.name.as_deref()).filter(|_| in_search) {
                Some(name) => self.catalog.fill(SEARCH_GREETING, [name]),
                None => self.text(SEARCH_PLACEHOLDER).to_owned(),
            };
            context.draw_text(
                &words,
                TextStyle::Search,
                after_caret,
                palette.text_tertiary,
                TextAlignment::Leading,
            )?;
        } else {
            let laid = LogicalRect {
                left: query_left - shift,
                right: query_left - shift + text_width.ceil() + 2.0,
                ..row
            };
            let selection = self.query.selection();
            context.with_clip(row, |context| {
                if let Some((start, end)) = selection {
                    let selected = LogicalRect {
                        left: layout.stop(start),
                        top: middle - 12.0,
                        right: layout.stop(end),
                        bottom: middle + 12.0,
                    };
                    context.fill_rect(selected, palette.text_selection)?;
                }
                context.draw_text(&query, TextStyle::Search, laid, palette.text_primary, TextAlignment::Leading)
            })?;
            self.hits.push((row, Target::Query));
        }
        let caret_left = (layout.stop(self.query.caret()) + CARET_GAP).min(right_slot - caret_width(self.style));
        self.fields.query = Some(layout);
        let caret_height = match self.style {
            BarStyle::Premium => 20.0,
            BarStyle::Console => 18.0,
        };
        let scale = context.dpi_scale();
        self.motion.caret_rect = Some(LogicalRect {
            left: scale.snap(caret_left),
            top: middle - caret_height / 2.0,
            right: scale.snap(caret_left) + caret_width(self.style),
            bottom: middle + caret_height / 2.0,
        });

        self.draw_search_divider(context, palette.stroke_subtle)
    }

    /// The divider under the row, over the column only, meeting the panel's.
    fn draw_search_divider(&self, context: &mut RenderContext<'_>, color: Color) -> Result<(), RenderError> {
        let pixel = context.dpi_scale().device_pixel();
        context.fill_rect(
            LogicalRect {
                top: SEARCH_HEIGHT,
                bottom: SEARCH_HEIGHT + pixel,
                ..self.geometry().column
            },
            color,
        )
    }

    /// The avatar in the row's first slot: one control, its plate shown
    /// pressed or while its menu is open, answering a click with the menu.
    fn draw_search_avatar(&mut self, context: &mut RenderContext<'_>, palette: &Palette) -> Result<(), RenderError> {
        let head = self.account_head();
        let slot = head.avatar;
        let renaming = self.renaming_in_search();
        if !renaming {
            let held = self.arrange.menu.as_ref().is_some_and(|menu| menu.is_account());
            let plate = LogicalRect {
                left: slot.left - PLATE_MARGIN,
                top: slot.top - PLATE_MARGIN,
                right: slot.right + PLATE_MARGIN,
                bottom: slot.bottom + PLATE_MARGIN,
            };
            self.control_plate(context, palette, Target::Account, plate, None, held)?;
        }
        let avatar = avatar_box(self.style, head.avatar_side, slot.left, (slot.top + slot.bottom) / 2.0);
        let picture = self.account.view.picture.clone();
        self.account.picture_missing = draw_avatar(context, palette, (self.style, self.finish()), &picture, avatar)?;
        if !renaming {
            self.hits.push((head.hit, Target::Account));
        }
        Ok(())
    }
}

/// The first word of the name the head shows, for the greeting; none when
/// no name shows.
fn first_name(name: Option<&str>) -> Option<&str> {
    name?.split_whitespace().next()
}

fn caret_width(style: BarStyle) -> f32 {
    match style {
        BarStyle::Premium => 2.0,
        BarStyle::Console => 8.0,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::first_name;
    use crate::ui::start::start_copy::{SEARCH_GREETING, SEARCH_PLACEHOLDER};
    use crate::ui::start::start_tests::opened;

    #[test]
    fn the_greeting_takes_the_first_word_of_the_name_and_none_without_a_name() {
        assert_eq!(first_name(Some("Ada Lovelace")), Some("Ada"));
        assert_eq!(first_name(Some("  Ada ")), Some("Ada"));
        assert_eq!(first_name(Some("   ")), None);
        assert_eq!(first_name(None), None);
    }

    #[test]
    fn the_greeting_and_the_plain_placeholder_are_told_apart() {
        let start = opened(Vec::new());
        assert_eq!(start.catalog.fill(SEARCH_GREETING, ["Ada"]), "Search, Ada");
        assert!(!start.text(SEARCH_PLACEHOLDER).contains("Ada"));
    }
}
