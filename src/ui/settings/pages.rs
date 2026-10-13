//! The settings app's pages, in the order the rail lists them, each with its
//! name and glyph. A page whose features are not built yet is absent, never
//! a page that says "coming soon". About sits apart, at the rail's foot.

// -- Crate Imports --
use super::copy;
use super::rows::{RowId, page_rows};
use crate::config::SettingKey;
use crate::locale::TextKey;
use crate::render::Glyph;
use crate::ui::glyphs::{glyph_edit, glyph_set, glyph_settings};

/// A page of the settings app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The first run's page, at the top of the rail only while it is shown.
    GetStarted,
    Appearance,
    Screens,
    Bar,
    Calendar,
    QuickSettings,
    Start,
    Commands,
    Hives,
    Keyboard,
    Setup,
    About,
    /// The colours and the Start button, reached from Appearance; the rail
    /// lists neither.
    Colours,
    StartButton,
    /// The tray's icons, reached from the Bar page.
    Tray,
    /// Replacing the Windows taskbar, reached from About.
    Taskbar,
}

impl Page {
    /// Every page, in rail order, Colours and the Start button after the
    /// Appearance they belong to; About last.
    pub const ALL: [Page; 16] = [
        Page::GetStarted,
        Page::Appearance,
        Page::Colours,
        Page::StartButton,
        Page::Screens,
        Page::Bar,
        Page::Calendar,
        Page::QuickSettings,
        Page::Tray,
        Page::Start,
        Page::Commands,
        Page::Hives,
        Page::Keyboard,
        Page::Setup,
        Page::About,
        Page::Taskbar,
    ];

    pub fn name(self) -> TextKey {
        match self {
            Page::GetStarted => copy::PAGE_GET_STARTED,
            Page::Appearance => copy::PAGE_APPEARANCE,
            Page::Screens => copy::PAGE_SCREENS,
            Page::Bar => copy::PAGE_BAR,
            Page::Calendar => copy::PAGE_CALENDAR,
            Page::QuickSettings => copy::PAGE_QUICK_SETTINGS,
            Page::Start => copy::PAGE_START,
            Page::Commands => copy::PAGE_COMMANDS,
            Page::Hives => copy::PAGE_HIVES,
            Page::Keyboard => copy::PAGE_KEYBOARD,
            Page::Setup => copy::PAGE_SETUP,
            Page::About => copy::PAGE_ABOUT,
            Page::Colours => copy::PAGE_COLOURS,
            Page::StartButton => copy::PAGE_START_BUTTON,
            Page::Tray => copy::PAGE_TRAY,
            Page::Taskbar => copy::PAGE_TASKBAR,
        }
    }

    pub(in crate::ui) fn glyph(self) -> &'static Glyph {
        match self {
            Page::GetStarted => &glyph_settings::HEXWAY,
            Page::Appearance => &glyph_edit::PENCIL,
            Page::Screens => &glyph_set::DESKTOP,
            Page::Bar | Page::Tray => &glyph_settings::WINDOW,
            Page::Calendar => &glyph_settings::CALENDAR,
            Page::QuickSettings => &glyph_set::SETTINGS,
            Page::Start => &glyph_set::APPS,
            Page::Commands => &glyph_set::SEQUENCE,
            Page::Hives => &glyph_settings::HONEYCOMB,
            Page::Keyboard => &glyph_settings::KEYBOARD,
            Page::Setup => &glyph_set::PAGE,
            Page::About | Page::Taskbar => &glyph_edit::EXTERNAL,
            Page::Colours | Page::StartButton => &glyph_edit::PENCIL,
        }
    }

    /// Whether the rail lists the page: the look's own pages it does not.
    pub(in crate::ui) fn on_rail(self) -> bool {
        !matches!(self, Page::Colours | Page::StartButton | Page::Calendar | Page::QuickSettings | Page::Tray | Page::Taskbar)
    }

    /// The keys the page's rows write, each once: what resetting the page
    /// takes out.
    pub fn keys(self) -> Vec<SettingKey> {
        let mut keys: Vec<SettingKey> = Vec::new();
        for spec in page_rows(self) {
            let written = match spec.id {
                RowId::PreviewDelay => vec![SettingKey::WindowPreviews, SettingKey::PreviewDelay],
                RowId::WorldClocks => super::status_page::RESET_KEYS.to_vec(),
                _ => spec.key.into_iter().collect(),
            };
            for key in written {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        keys
    }
}

