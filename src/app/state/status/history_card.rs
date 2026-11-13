//! The words of the tip over an action icon of a History panel row: Copy,
//! Copy file, Show in folder, and the star, which says whether the colour is
//! starred. The tip follows the pointer as the tray face's cards do
//! (`hover_card`). The history window's rows have the same icons and the same
//! words (`RowAct::tip`).

// -- Crate Imports --
use crate::locale::Catalog;
use crate::ui::CardContent;
use crate::ui::RowAct;

/// What the tip over the action icon `act` says.
pub(super) fn history_action_content(act: RowAct, catalog: &Catalog) -> CardContent {
    CardContent { title: None, lines: vec![catalog.text(act.tip()).to_owned()] }
}
