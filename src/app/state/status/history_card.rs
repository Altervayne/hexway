//! The words of the tip over an action icon of a History panel row: Copy,
//! Copy file, Show in folder, and the star, which says whether the colour is
//! starred. The tip follows the pointer as the tray face's cards do
//! (`hover_card`).

// -- Crate Imports --
use crate::locale::Catalog;
use crate::ui::CardContent;
use crate::ui::RowAct;
use crate::ui::copy::{
    HISTORY_TIP_COPY, HISTORY_TIP_COPY_FILE, HISTORY_TIP_SHOW_FOLDER, HISTORY_TIP_STAR, HISTORY_TIP_STARRED,
};

/// What the tip over the action icon `act` says.
pub(super) fn history_action_content(act: RowAct, catalog: &Catalog) -> CardContent {
    let words = match act {
        RowAct::Copy | RowAct::CopyImage => HISTORY_TIP_COPY,
        RowAct::CopyFile => HISTORY_TIP_COPY_FILE,
        RowAct::Open | RowAct::ShowInFolder => HISTORY_TIP_SHOW_FOLDER,
        RowAct::Star { on: false } => HISTORY_TIP_STAR,
        RowAct::Star { on: true } => HISTORY_TIP_STARRED,
    };
    CardContent { title: None, lines: vec![catalog.text(words).to_owned()] }
}
