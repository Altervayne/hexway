//! The widths of the words a tab strip shows, kept between frames: a name
//! is measured once for the style and the scale it shows at, and measured
//! again only when either changes. The kept widths stay few.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::render::DpiScale;

/// The most widths kept; past it they start over.
const MOST: usize = 256;

/// Words measured in the caption style, for one style and one scale.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui::start) struct TextWidths {
    measured_for: Option<(BarStyle, DpiScale)>,
    widths: Vec<(String, f32)>,
}

impl TextWidths {
    /// Keep the widths only when they were measured for `style` at `scale`.
    pub(in crate::ui::start) fn keep_for(&mut self, style: BarStyle, scale: DpiScale) {
        if self.measured_for != Some((style, scale)) || self.widths.len() > MOST {
            self.widths.clear();
            self.measured_for = Some((style, scale));
        }
    }

    /// The width of `text`, measured by `measure` the first time it shows.
    pub(in crate::ui::start) fn width(&mut self, text: &str, measure: impl FnOnce() -> f32) -> f32 {
        if let Some((_, width)) = self.widths.iter().find(|(kept, _)| kept == text) {
            return *width;
        }
        let width = measure();
        self.widths.push((text.to_owned(), width));
        width
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::TextWidths;
    use crate::config::BarStyle;
    use crate::render::DpiScale;

    #[test]
    fn a_name_is_measured_once_until_the_style_or_the_scale_changes() {
        let mut widths = TextWidths::default();
        let mut measured = 0;
        let mut measure = |widths: &mut TextWidths| {
            widths.width("Proton", || {
                measured += 1;
                42.0
            })
        };
        widths.keep_for(BarStyle::Premium, DpiScale::from_dots_per_inch(96));
        assert_eq!(measure(&mut widths), 42.0);
        widths.keep_for(BarStyle::Premium, DpiScale::from_dots_per_inch(96));
        assert_eq!(measure(&mut widths), 42.0);
        widths.keep_for(BarStyle::Console, DpiScale::from_dots_per_inch(96));
        measure(&mut widths);
        widths.keep_for(BarStyle::Console, DpiScale::from_dots_per_inch(144));
        measure(&mut widths);
        drop(measure);
        assert_eq!(measured, 3, "once, then once per style and scale");
    }
}
