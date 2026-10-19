//! The words of the Start page's Terminal card: its row, a shell chosen that
//! this PC lacks, the line a quick command chosen as the terminal shows, and
//! the row's line while Windows PowerShell stands in.

// -- Crate Imports --
use super::row_copy::{RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

const GROUP_TERMINAL: TextKey = TextKey::new("settings.group.terminal");

pub const TERMINAL_OPENS: RowCopy = copy(
    GROUP_TERMINAL,
    TextKey::new("settings.row.terminal_opens.label"),
    TextKey::new("settings.row.terminal_opens.help"),
    TextKey::new("settings.row.terminal_opens.keywords"),
)
.with_step(TextKey::new("settings.row.terminal_opens.step"));

/// A shell chosen that this PC lacks, in the list. {shell}: its name.
pub const SHELL_GONE: TemplateKey<1> = TemplateKey::new("settings.terminal.gone", ["shell"]);
/// The row's line meanwhile. {shell}: its name.
pub const SHELL_GONE_LINE: TemplateKey<1> = TemplateKey::new("settings.terminal.gone_line", ["shell"]);
/// The last line: a quick command of the person's own.
pub const SHELL_CUSTOM: TextKey = TextKey::new("settings.terminal.custom");
/// The same line once one is chosen. {name}: the quick command's name.
pub const SHELL_CUSTOM_NAMED: TemplateKey<1> = TemplateKey::new("settings.terminal.custom_named", ["name"]);
/// The button on it that opens that quick command.
pub const SHELL_CHANGE: TextKey = TextKey::new("settings.terminal.change");
