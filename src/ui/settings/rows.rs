//! Every row of the settings app as data: its page and group, its label and
//! help line, the words search finds it by (Windows' own included), the sheet
//! its info button opens, the key it writes, and its control. Pages, search
//! and drawing all read this one table, so a row is described once.

// Submodules.
mod licence_row;
mod row_id;

// -- Crate Imports --
use super::copy::{self, RowCopy};
use super::look_rows::{APPEARANCE, BAR};
use super::other_rows::{ABOUT, COMMANDS, GET_STARTED, HIVES, KEYBOARD, SETUP};
use super::module_rows::BoardRow;
use super::start_rows::START;
use super::pages::Page;
use super::screen_rows::SCREENS;
pub use licence_row::LicenceFacts;
pub(in crate::ui) use licence_row::LicenceRow;
pub(in crate::ui) use row_id::RowId;
use crate::config::SettingKey;
use crate::locale::TextKey;

/// What a row draws as its control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Control {
    /// One of these labels.
    Segmented(&'static [TextKey]),
    /// The same track, each of its labels on or off on its own.
    Toggles(&'static [TextKey]),
    Switch,
    Checkbox,
    /// The curated accents, then Custom.
    Swatches,
    /// A `#RRGGBB` field with the guard's verdict under it.
    HexField,
    /// A chord with Change and Clear.
    Hotkey,
    /// A fixed key's keycaps, which nothing changes.
    Keys,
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
    /// The shells this PC has, one per line, then a quick command.
    Shells,
    /// One of these, one per line.
    Radio(&'static [TextKey]),
    /// The connected screens, each with its bar, and Identify.
    ScreenMap,
    /// Four edges round a screen.
    EdgeCross,
    /// Start's account layouts as thumbnails, one chosen.
    AccountLayouts,
    /// What a dock does for a window as pictures, one chosen.
    DockRooms,
    /// One of these, each as a picture on a card.
    Pictures(&'static [TextKey]),
    /// The same as small pictures.
    PictureKeys(&'static [TextKey]),
    /// Nothing: the label and help say it all.
    Note,
    /// A value shown at the row's end, as text: Hexway's version.
    Value,
    /// The buttons that go with what the last look for updates said.
    Updates,
    /// The whole row opens this page, marked with a chevron.
    Door(Page),
    /// The editors' controls: a text field, a path field with Browse, a list
    /// to pick from, a step row's station and chevron, an open step's
    /// actions (or a paused step's answers), the kinds a new step starts
    /// from, a step's zone picker and the layout stage.
    TextField,
    PathField(crate::ui::start::PathKind),
    Choices,
    StepHead,
    StepActions,
    KindChips,
    ZonePicker,
    LayoutStage,
    /// The colours' own controls: the preview, a seed's field and sliders,
    /// the checks, the object colours, a user preset's field and buttons.
    Theme,
    /// The hive editor's own controls: a hive's Edit, the name field, the
    /// colours, a member's buttons, the arrangement map.
    HiveEditor,
    /// The calendar files, the world clocks and the bar's order: own lines.
    Status,
    /// The quick ring's items, on a card of their own.
    Ring,
    /// A card for every module, on no card of their own.
    ModuleCards,
}

impl Control {
    /// The words of its choices, for a control whose choices the table names.
    pub(in crate::ui) fn labels(self) -> Option<&'static [TextKey]> {
        match self {
            Control::Segmented(labels) | Control::Toggles(labels) | Control::Radio(labels) | Control::Pictures(labels) | Control::PictureKeys(labels) => Some(labels),
            _ => None,
        }
    }

    /// Whether its choices are cards or keys of the shared kind.
    pub(super) fn is_pictures(self) -> bool {
        matches!(self, Control::Pictures(_) | Control::PictureKeys(_))
    }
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
    /// The sheet its info button opens.
    pub(in crate::ui) detail: Option<&'static copy::Sheet>,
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
        detail: copy.detail,
        key,
        control,
    }
}

pub(in crate::ui) const ON_OFF: Control = Control::Switch;
pub(super) const STYLES: Control = Control::PictureKeys(copy::STYLE_CHOICES);

/// The rows of `page`, in order. The Keyboard page's hive rows come from the
/// model, after these.
pub(in crate::ui) fn page_rows(page: Page) -> &'static [RowSpec] {
    match page {
        Page::GetStarted => GET_STARTED,
        Page::Appearance => APPEARANCE,
        Page::Screens => SCREENS,
        Page::Bar => BAR,
        Page::Start => START,
        Page::Commands => COMMANDS,
        Page::Hives => HIVES,
        Page::QuickRing => super::ring_page::QUICK_RING,
        Page::Calendar => super::status_page::CALENDAR,
        Page::QuickSettings => super::status_page::QUICK_SETTINGS,
        Page::Tray => super::status_page::TRAY,
        Page::Taskbar => super::taskbar_page::TASKBAR,
        Page::Keyboard => KEYBOARD,
        Page::Modules => super::module_rows::MODULES,
        Page::Hexpick => super::module_rows::HEXPICK,
        Page::Hexsnap => super::snap_rows::HEXSNAP,
        Page::Hexspan => super::module_rows::HEXSPAN,
        Page::Hexboard => super::module_rows::HEXBOARD,
        Page::Setup => SETUP,
        Page::About => ABOUT,
        Page::Colours => super::colours::COLOURS,
        Page::StartButton => super::colours::START_BUTTON_PAGE,
        // Its rows are the record's, from the model.
        Page::Record | Page::ColourHistory | Page::Converter | Page::ModulesHistory | Page::Update => &[],
    }
}

/// The one page a row shown on several pages belongs to, for Reset and
/// search; `None` for a row on one page.
pub(in crate::ui) fn home_of(id: RowId) -> Option<Page> {
    Some(match id {
        RowId::Preset => Page::Appearance,
        RowId::Alignment => Page::Bar,
        RowId::StartHotkey | RowId::OpenStart => Page::Start,
        RowId::PutBackHotkey => Page::Hives,
        RowId::RingHotkey => Page::QuickRing,
        RowId::QuietHotkey => Page::QuickSettings,
        RowId::StartWithWindows => Page::About,
        RowId::Handover => Page::Setup,
        RowId::WinKeyStart | RowId::WinKeyShortcuts | RowId::LeaveWinKeyTo => Page::Taskbar,
        RowId::Board(BoardRow::WinV) => Page::Hexboard,
        _ => return None,
    })
}

/// A hive's hotkey row, for the Keyboard page.
pub(in crate::ui) const HIVE_HOTKEY: RowSpec = row(
    RowId::HiveHotkey(0),
    copy::HIVE_HOTKEY,
    None,
    Control::Hotkey,
);

/// The row `id` is on its own page, or on the Keyboard page for a hive.
pub(in crate::ui) fn spec_of(id: RowId) -> Option<RowSpec> {
    if let RowId::HiveHotkey(index) = id {
        return Some(RowSpec {
            id: RowId::HiveHotkey(index),
            ..HIVE_HOTKEY
        });
    }
    if let Some(spec) = super::colours::model_spec(id) {
        return Some(spec);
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
    use super::page_rows;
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
                if let Some(options) = spec.control.labels() {
                    assert!(options.len() >= 2, "{:?}", spec.id);
                }
                let label = super::super::page_words::row_label(spec, crate::locale::Catalog::english());
                assert!(label.is_some_and(|label| !label.is_empty()), "{:?}", spec.id);
            }
        }
    }
}
