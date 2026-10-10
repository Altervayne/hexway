//! Every row of the settings app as data: its page and group, its label and
//! help line, the words search finds it by (Windows' own included), the key
//! it writes, and its control. Pages, search and drawing all read this one
//! table, so a row is described once.

// -- Crate Imports --
use super::copy::{self, RowCopy};
use super::look_rows::{APPEARANCE, BAR};
use super::other_rows::{ABOUT, HIVES, KEYBOARD, SETUP, START};
use super::pages::Page;
use super::screen_rows::SCREENS;
use crate::config::{BarModule, Detail, SettingKey};
use crate::locale::TextKey;

/// A row of the settings app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum RowId {
    Preset,
    Form,
    BarStyle,
    StartStyle,
    Detail(Detail),
    Accent,
    CustomAccent,
    Thickness,
    Width,
    Motion,
    WindowButtons,
    Grouping,
    ShowPins,
    WideExpand,
    PreviewDelay,
    ClockSeconds,
    SampleInterval,
    OpenStart,
    EditLayout,
    LockLayout,
    Band,
    StartHotkey,
    HiveMode,
    Outlines,
    MemberTabs,
    PutBackHotkey,
    /// A hive's hotkey, by its place in the model's list.
    HiveHotkey(usize),
    ConfigFile,
    Locks,
    Backups,
    ResetAll,
    Folders,
    WindowsTaskbar,
    Quit,
    Language,
    /// The page's own "Reset ... to defaults" row.
    ResetPage(Page),
    ScreenMap,
    ScreenBar,
    ScreenEdge,
    ScreenThickness,
    ScreenWidth,
    ScreenForm,
    ScreenContent,
    /// A module's switch on a custom bar.
    ScreenModule(BarModule),
    ScreenWindows,
    EdgeEverywhere,
    NewScreens,
    NotConnected,
    ScreenVisibility,
    RevealDelay,
    HideDelay,
    HiddenLook,
    CorridorOnLine,
    AttentionReveal,
    /// Which windows every bar lists, unless a screen chooses its own.
    WindowScope,
    IslandsReveal,
    KeepStatusVisible,
    HotkeyScreen,
    Fullscreen,
}

/// What a row draws as its control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Control {
    /// One of these labels.
    Segmented(&'static [TextKey]),
    Switch,
    Checkbox,
    /// The curated accents, then Custom.
    Swatches,
    /// A `#RRGGBB` field with the guard's verdict under it.
    HexField,
    /// A chord with Change and Clear.
    Hotkey,
    /// The band's chips as a list.
    BandList,
    /// A button doing what its label says.
    Button(TextKey),
    /// Lines of text with an action each: locks, folders.
    Lines,
    /// A button that opens the inline confirm.
    Confirm(TextKey),
    /// The languages, Windows' first: one per line.
    Languages,
    /// One of these, one per line.
    Radio(&'static [TextKey]),
    /// The connected screens, each with its bar, and Identify.
    ScreenMap,
    /// Four edges round a screen.
    EdgeCross,
    /// Nothing: the label and help say it all.
    Note,
}

/// One row's description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct RowSpec {
    pub(in crate::ui) id: RowId,
    pub(in crate::ui) group: TextKey,
    /// `None` when the row's label is a name it takes from the model.
    pub(in crate::ui) label: Option<TextKey>,
    pub(in crate::ui) help: Option<TextKey>,
    /// More words search finds the row by, Windows' among them.
    pub(in crate::ui) keywords: TextKey,
    /// The setting as the history names it inside a step.
    pub(in crate::ui) step: Option<TextKey>,
    pub(in crate::ui) key: Option<SettingKey>,
    pub(in crate::ui) control: Control,
}

pub(super) const fn row(
    id: RowId,
    copy: RowCopy,
    key: Option<SettingKey>,
    control: Control,
) -> RowSpec {
    RowSpec {
        id,
        group: copy.group,
        label: copy.label,
        help: copy.help,
        keywords: copy.keywords,
        step: copy.step,
        key,
        control,
    }
}

pub(super) const ON_OFF: Control = Control::Switch;
pub(super) const STYLES: Control = Control::Segmented(copy::STYLE_CHOICES);

/// The rows of `page`, in order. The Keyboard page's hive rows come from the
/// model, after these.
pub(in crate::ui) fn page_rows(page: Page) -> &'static [RowSpec] {
    match page {
        Page::Appearance => APPEARANCE,
        Page::Screens => SCREENS,
        Page::Bar => BAR,
        Page::Start => START,
        Page::Hives => HIVES,
        Page::Keyboard => KEYBOARD,
        Page::Setup => SETUP,
        Page::About => ABOUT,
    }
}

/// A hive's hotkey row, for the Keyboard page.
pub(in crate::ui) const HIVE_HOTKEY: RowSpec = row(
    RowId::HiveHotkey(0),
    copy::HIVE_HOTKEY,
    None,
    Control::Hotkey,
);

impl Page {
    /// The keys the page's rows write, each once: what resetting the page
    /// takes out.
    pub fn keys(self) -> Vec<SettingKey> {
        let mut keys: Vec<SettingKey> = Vec::new();
        for spec in page_rows(self) {
            let written = match spec.id {
                RowId::PreviewDelay => vec![SettingKey::WindowPreviews, SettingKey::PreviewDelay],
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

/// The row `id` is on its own page, or on the Keyboard page for a hive.
pub(in crate::ui) fn spec_of(id: RowId) -> Option<RowSpec> {
    if let RowId::HiveHotkey(index) = id {
        return Some(RowSpec {
            id: RowId::HiveHotkey(index),
            ..HIVE_HOTKEY
        });
    }
    Page::ALL
        .into_iter()
        .flat_map(page_rows)
        .find(|spec| spec.id == id)
        .copied()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Control, page_rows};
    use crate::ui::settings::pages::Page;

    #[test]
    fn a_row_appears_once_on_each_page_and_every_choice_has_a_label() {
        for page in Page::ALL {
            let rows = page_rows(page);
            for (index, spec) in rows.iter().enumerate() {
                assert!(
                    rows[index + 1..].iter().all(|other| other.id != spec.id),
                    "{page:?} {:?}",
                    spec.id
                );
                if let Control::Segmented(options) = spec.control {
                    assert!(options.len() >= 2, "{:?}", spec.id);
                }
                assert!(spec.label.is_some(), "{:?}", spec.id);
            }
        }
    }
}
