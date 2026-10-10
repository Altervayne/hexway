//! The settings app's pages, in the order the rail lists them, each with its
//! name and glyph. A page whose features are not built yet is absent, never
//! a page that says "coming soon". About sits apart, at the rail's foot.

// -- Crate Imports --
use super::copy;
use crate::locale::TextKey;
use crate::render::Glyph;
use crate::ui::glyphs::{glyph_edit, glyph_set, glyph_settings};

/// A page of the settings app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Appearance,
    Screens,
    Bar,
    Start,
    Hives,
    Keyboard,
    Setup,
    About,
}

impl Page {
    /// Every page, in rail order; About last.
    pub const ALL: [Page; 8] = [
        Page::Appearance,
        Page::Screens,
        Page::Bar,
        Page::Start,
        Page::Hives,
        Page::Keyboard,
        Page::Setup,
        Page::About,
    ];

    pub fn name(self) -> TextKey {
        match self {
            Page::Appearance => copy::PAGE_APPEARANCE,
            Page::Screens => copy::PAGE_SCREENS,
            Page::Bar => copy::PAGE_BAR,
            Page::Start => copy::PAGE_START,
            Page::Hives => copy::PAGE_HIVES,
            Page::Keyboard => copy::PAGE_KEYBOARD,
            Page::Setup => copy::PAGE_SETUP,
            Page::About => copy::PAGE_ABOUT,
        }
    }

    pub(in crate::ui) fn glyph(self) -> &'static Glyph {
        match self {
            Page::Appearance => &glyph_edit::PENCIL,
            Page::Screens => &glyph_set::DESKTOP,
            Page::Bar => &glyph_settings::WINDOW,
            Page::Start => &glyph_set::APPS,
            Page::Hives => &glyph_settings::HONEYCOMB,
            Page::Keyboard => &glyph_settings::KEYBOARD,
            Page::Setup => &glyph_set::PAGE,
            Page::About => &glyph_edit::EXTERNAL,
        }
    }
}
