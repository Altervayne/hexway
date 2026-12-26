//! What the notch says of the shelf: one line under the bar's own, its name
//! and then how much it holds.

// -- Crate Imports --
use crate::locale::Catalog;
use crate::render::{Color, Error as RenderError, LogicalRect, MeasureContext, RenderContext, TextAlignment, TextStyle};
use crate::ui::copy::{Phrase, SHELF_EMPTY, SHELF_FILES, SHELF_NAME, SHELF_UNREAD};
use crate::ui::status::middle_trimmed;

/// The line's top and height, and the least room under it and beside it.
const TOP: f32 = 37.0;
const HEIGHT: f32 = 22.0;
const UNDER: f32 = 10.0;
const SIDES: f32 = 52.0;
const GAP: f32 = 8.0;
/// The widest notch words make.
pub(super) const WIDEST: f32 = 460.0;
/// How far down a notch goes that says something.
pub(super) const WORDS_FOOT: f32 = TOP + HEIGHT + UNDER;

const NAME: TextStyle = TextStyle::BarValue;
const SAYS: TextStyle = TextStyle::PlateName;

/// What the notch says of the shelf.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShelfSummary {
    pub files: usize,
    /// The name of the one put on it last.
    pub latest: String,
    /// The list of them could not be read yet.
    pub unread: bool,
}

/// The line, worded and measured.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Words {
    name: String,
    says: String,
    room: (f32, f32),
}

impl Words {
    pub(super) fn of(summary: &ShelfSummary, catalog: &Catalog, measure: &MeasureContext<'_>) -> Words {
        let name = catalog.text(SHELF_NAME).to_owned();
        let wide = |text: &str| measure.measure_text(text, SAYS).width.ceil();
        let named = measure.measure_text(&name, NAME).width.ceil();
        let says = match summary.files {
            0 => catalog.text(if summary.unread { SHELF_UNREAD } else { SHELF_EMPTY }).to_owned(),
            files => {
                let says = |latest: String| Phrase::counted(SHELF_FILES, files).with("name", latest).render(catalog);
                // A name too long keeps its ending.
                let left = WIDEST - SIDES - GAP - named - wide(&says(String::new()));
                says(middle_trimmed(&summary.latest, left, &wide))
            }
        };
        let room = (named, wide(&says));
        Words { name, says, room }
    }

    fn length(&self) -> f32 {
        self.room.0 + GAP + self.room.1
    }

    /// How wide a notch holds them whole.
    pub(super) fn wide(&self) -> f32 {
        self.length() + SIDES
    }

    /// Draw them about `middle` in a notch `width` wide, in the main and the
    /// quieter of `inks`, `shown` of their strength.
    pub(super) fn draw(
        &self,
        context: &mut RenderContext<'_>,
        (middle, width): (f32, f32),
        (main, quiet): (Color, Color),
        shown: f32,
    ) -> Result<(), RenderError> {
        let room = width - SIDES;
        let left = middle - room.min(self.length()) / 2.0;
        let line = LogicalRect { left, top: TOP, right: middle + room / 2.0, bottom: TOP + HEIGHT };
        let says = LogicalRect { left: left + self.room.0 + GAP, ..line };
        context.draw_text(&self.name, NAME, line, main.with_alpha(main.alpha * shown), TextAlignment::Leading)?;
        context.draw_text(&self.says, SAYS, says, quiet.with_alpha(quiet.alpha * shown), TextAlignment::Leading)
    }
}
