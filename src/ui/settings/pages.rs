//! The settings app's pages, in the order the rail lists them, each with its
//! name and glyph, and the subpages listed under their parent. A page whose
//! features are not built yet is absent, never a page that says "coming
//! soon". About sits apart, at the rail's foot.

// -- Crate Imports --
use super::copy;
use super::rows::{RowId, home_of, page_rows};
use crate::config::{Module, SettingKey};
use crate::locale::TextKey;
use crate::render::Glyph;
use crate::ui::glyphs::{LOGO, glyph_edit, glyph_instruments, glyph_set, glyph_settings};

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
    QuickRing,
    Keyboard,
    /// The modules, and the history of what they make.
    Modules,
    /// A module's own settings, kept in its own file, under Modules. A module
    /// not added has no page.
    Hexpick,
    Hexsnap,
    Hexspan,
    Hexboard,
    /// Replacing the Windows taskbar.
    Taskbar,
    Setup,
    About,
    /// The colours and the Start button, under Appearance.
    Colours,
    StartButton,
    /// The tray's icons, under Bar.
    Tray,
    /// The one record an editor window holds: on no rail, found by no search.
    Record,
    /// What Hexpick's colour history window shows, what the converter
    /// window shows, and what the modules history window shows: on no rail,
    /// found by no search.
    ColourHistory,
    Converter,
    ModulesHistory,
    /// The window with a version's notes: on no rail, found by no search.
    Update,
}

impl Page {
    /// Every page, in rail order, each subpage after the page it belongs to;
    /// About last.
    pub const ALL: [Page; 22] = [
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
        Page::QuickRing,
        Page::Keyboard,
        Page::Modules,
        Page::Hexpick,
        Page::Hexsnap,
        Page::Hexspan,
        Page::Hexboard,
        Page::Taskbar,
        Page::Setup,
        Page::About,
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
            Page::Commands | Page::Record => copy::PAGE_COMMANDS,
            Page::Hives => copy::PAGE_HIVES,
            Page::QuickRing => copy::PAGE_QUICK_RING,
            Page::Keyboard => copy::PAGE_KEYBOARD,
            Page::Modules => copy::PAGE_MODULES,
            Page::Hexpick => copy::GROUP_HEXPICK,
            Page::Hexsnap => copy::GROUP_HEXSNAP,
            Page::Hexspan => copy::GROUP_HEXSPAN,
            Page::Hexboard => copy::GROUP_HEXBOARD,
            Page::Setup => copy::PAGE_SETUP,
            Page::About | Page::Update => copy::PAGE_ABOUT,
            Page::Colours => copy::PAGE_COLOURS,
            Page::StartButton => copy::PAGE_START_BUTTON,
            Page::Tray => copy::PAGE_TRAY,
            Page::Taskbar => copy::PAGE_TASKBAR,
            Page::ColourHistory => copy::HISTORY_TITLE,
            Page::Converter => crate::ui::converter::CONVERTER_TITLE,
            Page::ModulesHistory => crate::ui::copy::MODULES_HISTORY_TITLE,
        }
    }

    pub(in crate::ui) fn glyph(self) -> &'static Glyph {
        match self {
            Page::GetStarted => &LOGO,
            Page::Appearance => &glyph_edit::PENCIL,
            Page::Screens => &glyph_set::DESKTOP,
            Page::Bar | Page::Tray => &glyph_settings::WINDOW,
            Page::Calendar => &glyph_settings::CALENDAR,
            Page::QuickSettings => &glyph_set::SETTINGS,
            Page::Start => &glyph_set::APPS,
            Page::Commands | Page::Record => &glyph_set::SEQUENCE,
            Page::Hives => &glyph_settings::HONEYCOMB,
            Page::QuickRing => &glyph_set::CAPTURE,
            Page::Keyboard => &glyph_settings::KEYBOARD,
            // The modules' own pages wear their logos.
            Page::Modules | Page::Hexpick | Page::Hexsnap | Page::Hexspan | Page::Hexboard => &glyph_settings::MODULES,
            Page::ColourHistory => &glyph_instruments::EYEDROPPER,
            Page::Converter => &glyph_instruments::SWAP,
            Page::ModulesHistory => &crate::ui::glyphs::history_glyphs::HISTORY,
            Page::Setup => &glyph_set::PAGE,
            Page::Taskbar => &glyph_settings::TASKBAR,
            Page::About | Page::Update => &glyph_edit::EXTERNAL,
            Page::Colours | Page::StartButton => &glyph_edit::PENCIL,
        }
    }

    /// The page a subpage is listed under; `None` for a page of its own.
    pub(in crate::ui) fn parent(self) -> Option<Page> {
        match self {
            Page::Colours | Page::StartButton => Some(Page::Appearance),
            Page::Calendar | Page::QuickSettings | Page::Tray => Some(Page::Bar),
            Page::Hexpick | Page::Hexsnap | Page::Hexspan | Page::Hexboard => Some(Page::Modules),
            _ => None,
        }
    }

    /// The module whose own page this is; `None` for every other page.
    pub(in crate::ui) fn module(self) -> Option<Module> {
        match self {
            Page::Hexpick => Some(Module::Hexpick),
            Page::Hexsnap => Some(Module::Hexsnap),
            Page::Hexspan => Some(Module::Hexspan),
            Page::Hexboard => Some(Module::Hexboard),
            _ => None,
        }
    }

    /// `module`'s own page, where it has one.
    pub(in crate::ui) fn of_module(module: Module) -> Option<Page> {
        Page::ALL.into_iter().find(|page| page.module() == Some(module))
    }

    /// The subpages listed under the page, in order.
    pub(in crate::ui) fn children(self) -> &'static [Page] {
        match self {
            Page::Appearance => &[Page::Colours, Page::StartButton],
            Page::Bar => &[Page::Calendar, Page::QuickSettings, Page::Tray],
            Page::Modules => &[Page::Hexpick, Page::Hexsnap, Page::Hexspan, Page::Hexboard],
            _ => &[],
        }
    }

    /// The keys the page's rows write, each once: what resetting the page
    /// takes out. A row whose home is another page leaves its key there.
    pub fn keys(self) -> Vec<SettingKey> {
        let mut keys: Vec<SettingKey> = Vec::new();
        for spec in page_rows(self).iter().filter(|spec| home_of(spec.id).is_none_or(|home| home == self)) {
            let written = match spec.id {
                RowId::PreviewDelay => vec![SettingKey::WindowPreviews, SettingKey::PreviewDelay],
                RowId::BarStyle => vec![SettingKey::BarStyle, SettingKey::Style],
                RowId::WorldClocks => super::status_page::RESET_KEYS.to_vec(),
                // The card keeps which of its two views shows.
                RowId::RingItems => vec![SettingKey::RingEditor],
                // The name, picture, layout and notch size Start shows are the
                // person's cover: no page reset takes them, only their own
                // rows' resets.
                RowId::AccountName | RowId::AccountPicture | RowId::AccountLayout | RowId::NotchSize => Vec::new(),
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


// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::Page;
    use crate::config::SettingKey::{self, *};
    use crate::config::{SideItem, StoreOperation, reset_operations, store_from_text};

    /// A row's Reset, Start's page Reset and Reset all each take the side
    /// panel's list and the old band with it, so the default panel shows
    /// and the band never comes back through the read.
    #[test]
    fn every_reset_of_the_side_panel_takes_the_band_too() {
        let store = store_from_text("[start]\nband = builtin:lock\nside_items = divider, builtin:snip\n");
        let paths: [(&str, Vec<SettingKey>); 3] = [
            ("the row", vec![StartSideItems]),
            ("the page", Page::Start.keys()),
            ("all", SettingKey::ALL.into_iter().filter(|key| !key.kept_by_reset_all()).collect()),
        ];
        for (path, keys) in paths {
            let operations: Vec<StoreOperation> = keys.into_iter().flat_map(reset_operations).collect();
            let after = store.with_operations(&operations).expect("applies").0;
            assert!(after.line_texts().iter().all(|line| !line.starts_with("band") && !line.starts_with("side_items")), "{path}");
            let items = after.look().start_side_items.clone().unwrap_or_else(SideItem::default_items);
            assert_eq!(items, SideItem::default_items(), "{path}: the default panel");
        }
    }

    /// Each page's reset, pinned: a row that moves shows here in review.
    #[test]
    fn each_page_resets_exactly_its_own_settings() {
        let pinned: [(Page, &[SettingKey]); 7] = [
            (
                Page::Appearance,
                &[
                    Preset, Form, BarStyle, Style, StartStyle, Details, Material, LensColour, Accent, Surfaces, LivingMark, CalmOnSaver,
                    StartupReveal, DockStart, Magnification, DockRoom, Shelf, AppMenus, Thickness, Width, Motion,
                ],
            ),
            (
                Page::Bar,
                &[
                    MediaPlace, MediaPlaceCentred, ShowDesktopButton, WindowAlignment, WindowButtons, WindowGrouping, WindowShowPins,
                    WindowScope, WindowExpand, WindowPreviews, PreviewDelay, MinimizedPreviews, ClockSeconds,
                    SampleInterval,
                ],
            ),
            (Page::Start, &[StartLockLayout, StartSide, StartSideItems, StartTerminal, StartHotkey]),
            (Page::Hives, &[HiveDefaultMode, HiveOutlines, HiveMemberTabs, HivePutBackHotkey]),
            (Page::QuickRing, &[RingEditor, RingHotkey, RingSideButton, RingMouseClick, RingShape, RingSize]),
            (
                Page::Calendar,
                &[CalendarAgenda, CalendarNextEvent, WorldZone(0), WorldZone(1), WorldLabel(0), WorldLabel(1)],
            ),
            (
                Page::QuickSettings,
                &[
                    QuickIcons, QuickNetworkName, QuickBluetoothGuard, QuickIndicatorApps, QuietPresenting,
                    QuietHotkey, QuickWheel, QuickMiddleClick, QuickMixer, MediaTitles, MediaLinger, MediaHidden,
                ],
            ),
        ];
        for (page, keys) in pinned {
            assert_eq!(page.keys(), keys, "{page:?}");
        }
        assert_eq!(Page::Keyboard.keys(), [TrayHotkey, StepHotkey, HistoryHotkey], "the shortcuts shown there belong to their own pages");
        assert_eq!(Page::Taskbar.keys(), [LeaveWinKeyTo], "the Windows key group's home");
    }

    #[test]
    fn every_subpage_hangs_under_a_page_of_its_own() {
        for page in Page::ALL {
            if let Some(parent) = page.parent() {
                assert!(parent.parent().is_none() && parent.children().contains(&page), "{page:?}");
            }
            for child in page.children() {
                assert_eq!(child.parent(), Some(page));
            }
        }
    }
}
