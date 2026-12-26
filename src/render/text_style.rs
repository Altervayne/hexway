//! The text styles the layers above draw in, as a pure table: each role names
//! its family, size, line box, weight, figures, and tracking. The text core
//! turns each row into one pre-created format. Line boxes are uniform, so a
//! rect one line box tall places the baseline where a CSS `line-height` would.

// ##############
// # Text style #
// ##############

/// A closed set of role-named text styles. Each resolves to one format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    /// The time on a Wide vertical bar.
    Heading,
    /// The search query.
    Search,
    /// Rows, and the Start field's placeholder.
    Body,
    BodyStrong,
    /// The clock time and telemetry values.
    BarValue,
    /// The clock time on a slim vertical bar.
    SlimBarValue,
    /// The menus of the app a top bar names.
    BarMenu,
    /// The date and small values.
    Caption,
    CaptionStrong,
    /// An item's name on a quick ring's signpost.
    PlateName,
    /// Telemetry labels and short date lines, tracked out.
    Label,
    /// The console network lines.
    Readout,
    /// The person's name in Start's head: a row, two lines, stacked; and on
    /// console the larger and the smaller tracked-out label.
    NameRow,
    NameTwoLines,
    NameStacked,
    LabelLarge,
    LabelMedium,
    /// The value on Start's answer card.
    Answer,
    /// A screen's number as Identify shows it.
    Numeral,
    /// A recording's countdown, one digit, and two.
    Countdown,
    CountdownLong,
}

impl TextStyle {
    pub(super) const ALL: [TextStyle; 21] = [
        TextStyle::Heading,
        TextStyle::Search,
        TextStyle::Body,
        TextStyle::BodyStrong,
        TextStyle::BarValue,
        TextStyle::SlimBarValue,
        TextStyle::BarMenu,
        TextStyle::Caption,
        TextStyle::CaptionStrong,
        TextStyle::PlateName,
        TextStyle::Label,
        TextStyle::Readout,
        TextStyle::NameRow,
        TextStyle::NameTwoLines,
        TextStyle::NameStacked,
        TextStyle::LabelLarge,
        TextStyle::LabelMedium,
        TextStyle::Answer,
        TextStyle::Numeral,
        TextStyle::Countdown,
        TextStyle::CountdownLong,
    ];

    /// The style's position in `ALL`, which is also its format's index.
    pub(super) fn index(self) -> usize {
        TextStyle::ALL
            .iter()
            .position(|style| *style == self)
            .unwrap_or_default()
    }

    /// The height of one line of this style, in DIPs.
    pub fn line_box(self) -> f32 {
        self.spec().line_box
    }

    pub(super) fn spec(self) -> StyleSpec {
        let row = |family, size, line_box, semibold, tabular| StyleSpec {
            family,
            size,
            line_box,
            semibold,
            tabular,
            tracking: 0.0,
        };
        match self {
            TextStyle::Heading => row(FontFamily::Display, 20.0, 28.0, true, true),
            TextStyle::Search => row(FontFamily::Text, 16.0, 22.0, false, false),
            TextStyle::Body => row(FontFamily::Text, 14.0, 20.0, false, false),
            TextStyle::BodyStrong => row(FontFamily::Text, 14.0, 20.0, true, false),
            TextStyle::BarValue => row(FontFamily::Text, 14.0, 18.0, true, true),
            TextStyle::SlimBarValue => row(FontFamily::Text, 13.0, 18.0, true, true),
            TextStyle::BarMenu => row(FontFamily::Text, 13.0, 18.0, false, false),
            TextStyle::Caption => row(FontFamily::Text, 12.0, 16.0, false, true),
            TextStyle::CaptionStrong => row(FontFamily::Text, 12.0, 16.0, true, true),
            TextStyle::PlateName => row(FontFamily::Text, 13.0, 16.0, false, false),
            // Six percent of the size, after every character.
            TextStyle::Label => StyleSpec {
                tracking: 0.66,
                ..row(FontFamily::Small, 11.0, 14.0, true, true)
            },
            TextStyle::Readout => row(FontFamily::Small, 11.0, 12.0, false, true),
            TextStyle::NameRow => row(FontFamily::Text, 16.0, 22.0, true, false),
            TextStyle::NameTwoLines => row(FontFamily::Text, 15.0, 20.0, true, false),
            TextStyle::NameStacked => row(FontFamily::Display, 18.0, 24.0, true, false),
            // Six percent of the size, after every character.
            TextStyle::LabelLarge => StyleSpec {
                tracking: 0.78,
                ..row(FontFamily::Small, 13.0, 18.0, true, true)
            },
            TextStyle::LabelMedium => StyleSpec {
                tracking: 0.72,
                ..row(FontFamily::Small, 12.0, 16.0, true, true)
            },
            TextStyle::Answer => row(FontFamily::Display, 28.0, 36.0, true, true),
            TextStyle::Numeral => row(FontFamily::Display, 200.0, 200.0, true, true),
            TextStyle::Countdown => row(FontFamily::Display, 150.0, 150.0, true, true),
            TextStyle::CountdownLong => row(FontFamily::Display, 110.0, 110.0, true, true),
        }
    }
}

// ##############
// # Style spec #
// ##############

/// The optical size a style asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FontFamily {
    Text,
    Small,
    Display,
}

impl FontFamily {
    /// The variable family's name for this optical size.
    pub(super) fn name(self) -> &'static str {
        match self {
            FontFamily::Text => "Segoe UI Variable Text",
            FontFamily::Small => "Segoe UI Variable Small",
            FontFamily::Display => "Segoe UI Variable Display",
        }
    }
}

/// The family every optical size falls back to where the variable font is
/// missing.
pub(super) const FALLBACK_FAMILY: &str = "Segoe UI";

/// One style's row, in DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct StyleSpec {
    pub(super) family: FontFamily,
    pub(super) size: f32,
    pub(super) line_box: f32,
    pub(super) semibold: bool,
    /// Tabular figures, so a changing number keeps its width.
    pub(super) tabular: bool,
    /// Extra advance after every character.
    pub(super) tracking: f32,
}

/// Where the baseline sits in a uniform line box: half the leading above the
/// ascent, as CSS places it. `ascent` and `descent` are at the style's size.
pub(super) fn uniform_baseline(line_box: f32, ascent: f32, descent: f32) -> f32 {
    (line_box - (ascent + descent)) / 2.0 + ascent
}

// ##################
// # Text alignment #
// ##################

/// Horizontal alignment of text within its bounds, along the reading direction.
/// Vertical alignment is always centered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlignment {
    Leading,
    Center,
    Trailing,
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TextStyle, uniform_baseline};

    #[test]
    fn every_style_has_its_own_index_and_a_line_box_at_least_its_size() {
        for (position, style) in TextStyle::ALL.into_iter().enumerate() {
            assert_eq!(style.index(), position);
            let spec = style.spec();
            assert!(spec.line_box >= spec.size, "{style:?}");
        }
    }

    #[test]
    fn the_name_styles_set_each_head_layouts_name_in_its_own_size_and_line_box() {
        let sizes = |style: TextStyle| (style.spec().size, style.line_box(), style.spec().tracking);
        assert_eq!(sizes(TextStyle::NameRow), (16.0, 22.0, 0.0));
        assert_eq!(sizes(TextStyle::NameTwoLines), (15.0, 20.0, 0.0));
        assert_eq!(sizes(TextStyle::NameStacked), (18.0, 24.0, 0.0));
        assert_eq!(sizes(TextStyle::LabelLarge), (13.0, 18.0, 0.78));
        assert_eq!(sizes(TextStyle::LabelMedium), (12.0, 16.0, 0.72));
        for style in [TextStyle::NameRow, TextStyle::NameTwoLines, TextStyle::NameStacked, TextStyle::LabelLarge, TextStyle::LabelMedium] {
            assert!(style.spec().semibold, "{style:?}");
        }
    }

    #[test]
    fn the_baseline_splits_the_leading_evenly() {
        // A 14 DIP font with ascent 13 and descent 4 in an 18 DIP box: the
        // ink is 17 tall, so half of the 1 DIP leading sits above it.
        assert!((uniform_baseline(18.0, 13.0, 4.0) - 13.5).abs() < 1e-6);
        assert!((uniform_baseline(20.0, 10.0, 10.0) - 10.0).abs() < 1e-6);
    }
}
