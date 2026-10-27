//! A text field's right-click menu in Start, on the name field or the
//! query: Undo, Cut, Copy, Paste, Delete and Select all in Start's own menu,
//! each with its keys at the row's end, each off when it would do nothing
//! (Paste always on). A row does what its keys do, to the field the menu
//! opened on, whose selection the menu leaves as it was.

// -- Crate Imports --
use super::super::{Start, StartOutcome, Target};
use super::menu_row::{MenuAction, MenuField, MenuRow};
use crate::render::LogicalPoint;
use crate::ui::controls::{TextCommand, TextMenuRow, text_menu_rows};

impl Start {
    /// Open the menu of the field `target` names at `anchor`.
    pub(in crate::ui::start) fn open_text_menu(&mut self, target: Option<Target>, anchor: LogicalPoint) -> StartOutcome {
        let field = match target {
            Some(Target::NameField) => MenuField::Name,
            Some(Target::Query) => MenuField::Query,
            _ => return StartOutcome::unchanged(),
        };
        let edit = match field {
            MenuField::Name => match &self.arrange.name {
                Some(name) => &name.text,
                None => return StartOutcome::unchanged(),
            },
            MenuField::Query => &self.query,
        };
        let rows = text_menu_rows(edit)
            .into_iter()
            .map(|(row, offered)| MenuRow {
                label: self.text(row.label()).to_owned(),
                glyph: None,
                action: offered.then_some(MenuAction::Text(row.command())),
                note: None,
                checked: false,
                separated: matches!(row, TextMenuRow::Cut | TextMenuRow::SelectAll),
                chord: Some(self.text(row.chord()).to_owned()),
                well: None,
            })
            .collect();
        self.open_menu_for(rows, anchor, Some(field))
    }

    /// Open the name field's menu from the keyboard, under the field.
    pub(in crate::ui::start) fn open_name_menu(&mut self) -> StartOutcome {
        let Some(field) = self.name_field_rect() else {
            return StartOutcome::unchanged();
        };
        let anchor = LogicalPoint {
            x: field.left,
            y: field.bottom + 4.0,
        };
        let outcome = self.open_text_menu(Some(Target::NameField), anchor);
        if let Some(menu) = self.arrange.menu.as_mut() {
            menu.selected = menu.rows.iter().position(|row| row.action.is_some());
        }
        outcome
    }

    /// A row of a field's menu, done to `field`.
    pub(in crate::ui::start) fn field_menu_command(&mut self, field: MenuField, command: TextCommand) -> StartOutcome {
        match field {
            MenuField::Query => self.query_command(command),
            MenuField::Name => self.name_text_command(command),
        }
    }
}
