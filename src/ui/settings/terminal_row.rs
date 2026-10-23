//! The Start page's Terminal card: "Terminal opens", one line per shell this
//! PC has, named as Windows names it, then a quick command of the person's
//! own. A shell chosen that this PC lacks stays in the list, dimmed, and the
//! row says Windows PowerShell opens meanwhile. The last line makes a new
//! quick command that becomes Terminal's; once one is, the line names it and
//! its Change opens it. Choosing a line writes the shell by name, never by
//! path.

// -- Crate Imports --
use super::SettingsView;
use super::copy;
use super::model::SettingsModel;
use super::editor::{RecordOpen, RecordRequest};
use super::outcome::{SettingsAction, SettingsOutcome};
use super::radio_lines::RadioLine;
use super::row_controls::RowButton;
use super::rows::RowId;
use super::target::Target;
use super::control_size::LINE_ROW;
use crate::config::{Edit, TerminalChoice};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::controls::{ButtonKind, SMALL_BUTTON_HEIGHT, button_width};
use crate::ui::copy::Phrase;

/// One shell of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellLine {
    /// What choosing it writes.
    pub choice: TerminalChoice,
    /// Its name as Windows gives it, in the language shown.
    pub name: String,
    /// It is the one chosen, and this PC lacks it.
    pub gone: bool,
}

/// What the Terminal card lists, as the application finds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerminalModel {
    pub lines: Vec<ShellLine>,
    /// The line chosen; `None` while the choice is a quick command.
    pub chosen: Option<usize>,
    /// The quick command chosen as the terminal, by its record and its name.
    pub custom: Option<(String, String)>,
}

/// The edit choosing the shell at `index`, and its step; `None` for the line
/// chosen already or one this PC lacks.
pub(in crate::ui) fn shell_edit(model: &SettingsModel, index: usize) -> Option<(Vec<Edit>, Phrase)> {
    let line = model.terminal.lines.get(index)?;
    if line.gone || model.terminal.chosen == Some(index) {
        return None;
    }
    let label = Phrase::new(copy::STEP_CHOICE)
        .with_copy("setting", copy::TERMINAL_OPENS.step?)
        .with("choice", line.name.clone());
    Some((vec![Edit::StartTerminal(line.choice.clone())], label))
}

/// The row's line while a chosen shell is gone, in place of its help.
pub(in crate::ui) fn terminal_help(model: &SettingsModel, catalog: &Catalog) -> Option<String> {
    let gone = model.terminal.lines.iter().find(|line| line.gone)?;
    Some(catalog.fill(copy::SHELL_GONE_LINE, [&gone.name]))
}

impl SettingsView {
    /// Make a quick command in the editor window that becomes Terminal's in
    /// the same step that writes it.
    pub(in crate::ui) fn begin_terminal_command(&mut self) -> SettingsOutcome {
        let request = RecordRequest {
            for_terminal: true,
            ..RecordRequest::of(RecordOpen::NewCommand)
        };
        SettingsOutcome::action(SettingsAction::OpenRecord(request))
    }

    /// Open the quick command chosen as the terminal in the editor window.
    pub(in crate::ui) fn open_terminal_command(&mut self, record: &str) -> SettingsOutcome {
        let request = RecordRequest::of(RecordOpen::Record(record.to_owned()));
        SettingsOutcome::action(SettingsAction::OpenRecord(request))
    }

    /// The shells' lines, then the quick command's.
    pub(in crate::ui) fn draw_shells(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let terminal = self.model.terminal.clone();
        let names: Vec<String> = terminal
            .lines
            .iter()
            .map(|line| match line.gone {
                true => self.catalog.fill(copy::SHELL_GONE, [&line.name]),
                false => line.name.clone(),
            })
            .collect();
        let lines: Vec<RadioLine<'_>> = names
            .iter()
            .zip(&terminal.lines)
            .map(|(name, line)| RadioLine {
                name,
                after: None,
                off: line.gone,
            })
            .collect();
        let shells = LogicalRect {
            bottom: bounds.top + terminal.lines.len() as f32 * LINE_ROW,
            ..bounds
        };
        self.draw_radio_lines(context, palette, shells, (RowId::TerminalOpens, &lines), terminal.chosen, disabled)?;
        let custom_name = match &terminal.custom {
            Some((_, name)) => self.catalog.fill(copy::SHELL_CUSTOM_NAMED, [name]),
            None => self.catalog.text(copy::SHELL_CUSTOM).to_owned(),
        };
        let custom_line = LogicalRect {
            top: shells.bottom,
            bottom: shells.bottom + LINE_ROW,
            ..bounds
        };
        let custom = [RadioLine {
            name: &custom_name,
            after: None,
            off: false,
        }];
        let chosen = terminal.custom.is_some().then_some(0);
        let line_hit = self.hits.len();
        self.draw_radio_lines(context, palette, custom_line, (RowId::TerminalCustom, &custom), chosen, disabled)?;
        if terminal.custom.is_some() {
            let label = self.catalog.text(copy::SHELL_CHANGE);
            let width = button_width(context, label, true);
            let middle = (custom_line.top + custom_line.bottom) / 2.0;
            let change = LogicalRect {
                left: custom_line.right - 8.0 - width,
                top: middle - SMALL_BUTTON_HEIGHT / 2.0,
                right: custom_line.right - 8.0,
                bottom: middle + SMALL_BUTTON_HEIGHT / 2.0,
            };
            let button = RowButton {
                label,
                target: Target::Button(RowId::TerminalCustom),
                kind: ButtonKind::Plain,
                disabled,
            };
            self.draw_row_button(context, palette, change, button)?;
            // The button answers before the line it sits on.
            if self.hits.len() > line_hit + 1 {
                if let Some(hit) = self.hits.pop() {
                    self.hits.insert(line_hit, hit);
                }
            }
        }
        Ok(())
    }
}
