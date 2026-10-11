//! A field of a quick command or a routine step: its words, as a command's
//! or a step's, and the control it draws.

// -- Crate Imports --
use crate::locale::TextKey;
use crate::ui::settings::copy::{self, RowCopy, field_words};
use crate::ui::settings::rows::Control;
use crate::ui::start::PathKind;

/// A field of a command or a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Field {
    Target,
    /// The app an app step or command opens, picked by its name.
    App,
    Program,
    Arguments,
    Folder,
    Show,
    Elevated,
    AskFirst,
    Action,
    Query,
    Command,
    Hive,
    Wait,
    WaitForWindow,
    Timeout,
    Process,
    Title,
    Capture,
    Place,
    State,
    IfOpen,
    OnFailure,
}

impl Field {
    /// The field's words, as a command's or a step's.
    pub(super) fn words(self, step: bool) -> RowCopy {
        let (label, help): (TextKey, Option<TextKey>) = match self {
            Field::Target => (
                TextKey::new("editor.field.target"),
                Some(TextKey::new("editor.field.target_help")),
            ),
            Field::App => (
                TextKey::new("editor.field.app"),
                Some(TextKey::new("editor.field.app_help")),
            ),
            Field::Program => (TextKey::new("editor.field.program"), None),
            Field::Arguments => (
                TextKey::new("editor.field.arguments"),
                Some(TextKey::new("editor.field.arguments_help")),
            ),
            Field::Folder => (TextKey::new("editor.field.folder"), None),
            Field::Show => (TextKey::new("editor.field.show"), None),
            Field::Elevated => (TextKey::new("editor.field.elevated"), None),
            Field::AskFirst => (
                TextKey::new("editor.field.ask_first"),
                Some(TextKey::new("editor.field.ask_first_help")),
            ),
            Field::Action => (TextKey::new("editor.field.action"), None),
            Field::Query => (TextKey::new("editor.field.query"), None),
            Field::Command => (TextKey::new("editor.field.command"), None),
            Field::Hive => (TextKey::new("editor.field.hive"), None),
            Field::Wait => (TextKey::new("editor.field.wait"), None),
            Field::WaitForWindow => (TextKey::new("editor.field.wait_for_window"), None),
            Field::Timeout => (TextKey::new("editor.field.timeout"), None),
            Field::Process => (
                TextKey::new("editor.field.process"),
                Some(TextKey::new("editor.field.process_help")),
            ),
            Field::Title => (
                TextKey::new("editor.field.title"),
                Some(TextKey::new("editor.field.title_help")),
            ),
            Field::Capture => (
                TextKey::new("editor.field.capture"),
                Some(TextKey::new("editor.field.capture_help")),
            ),
            Field::Place => (TextKey::new("editor.field.place"), None),
            Field::State => (TextKey::new("editor.field.state"), None),
            Field::IfOpen => (TextKey::new("editor.field.if_open"), None),
            Field::OnFailure => (TextKey::new("editor.field.on_failure"), None),
        };
        field_words(step, label, help)
    }

    /// The control the field draws.
    pub(super) fn control(self) -> Control {
        match self {
            Field::Target => Control::PathField(PathKind::File),
            Field::Program => Control::PathField(PathKind::File),
            Field::Folder => Control::PathField(PathKind::Folder),
            Field::App | Field::Arguments | Field::Query | Field::Process | Field::Title => {
                Control::TextField
            }
            Field::Show => Control::Segmented(copy::SHOW_CHOICES),
            Field::State => Control::Segmented(copy::STATE_CHOICES),
            Field::OnFailure => Control::Segmented(copy::FAILURE_CHOICES),
            Field::Timeout => Control::Segmented(copy::TIMEOUT_CHOICES),
            Field::Wait => Control::Segmented(copy::WAIT_CHOICES),
            Field::Elevated | Field::AskFirst | Field::WaitForWindow | Field::IfOpen => {
                Control::Switch
            }
            Field::Action | Field::Command | Field::Hive => Control::Choices,
            Field::Capture => Control::Button(copy::CHOOSE_BUTTON),
            Field::Place => Control::ZonePicker,
        }
    }
}

/// The row a step's field is, for the history and its words.
pub(in crate::ui) fn field_label(field: Field) -> TextKey {
    field.words(true).label.unwrap_or(copy::GROUP_STEPS)
}
