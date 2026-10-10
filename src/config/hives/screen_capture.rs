//! The screens a capture names: each connected screen's record, matched or
//! drawn new. A screen the file holds no record of gets one in the same
//! commit as the capture; the history leaves it out of the step, since
//! another arrangement may come to name it.

// -- Crate Imports --
use crate::config::screens::ConnectedScreen;
use crate::config::settings::StoreOperation;
use crate::config::start::IdDrawer;

/// A screen connected now, as a capture records it: the record it matched,
/// if any, its clues and its own name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeenScreen {
    /// The screen record it matched, by id.
    pub record: Option<String>,
    pub clues: ConnectedScreen,
    pub name: Option<String>,
}

/// Each connected screen's record id, drawing one and inserting its record
/// for every screen the file holds none of.
pub(in crate::config) fn record_screens(
    screens: &[SeenScreen],
    drawer: &mut IdDrawer<'_>,
    operations: &mut Vec<StoreOperation>,
) -> Vec<String> {
    screens
        .iter()
        .map(|screen| match &screen.record {
            Some(id) => id.clone(),
            None => {
                let id = drawer.draw();
                operations.push(StoreOperation::InsertRecord {
                    section: format!("screen.{id}"),
                    lines: screen_lines(&id, screen),
                    after: None,
                });
                id
            }
        })
        .collect()
}

/// A screen record's lines: every clue the screen gives.
fn screen_lines(id: &str, screen: &SeenScreen) -> Vec<String> {
    let clues = &screen.clues;
    let mut lines = vec![format!("[screen.{id}]")];
    let mut push = |key: &str, value: Option<String>| {
        if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
            lines.push(format!("{key} = {}", value.trim()));
        }
    };
    push("device_path", clues.device_path.clone());
    push("edid_manufacturer", clues.manufacturer.clone());
    push("edid_product", clues.product.clone());
    push(
        "edid_serial_number",
        clues.serial_number.map(|number| number.to_string()),
    );
    push("edid_serial_text", clues.serial_text.clone());
    push("name", screen.name.clone());
    push(
        "position",
        clues
            .position
            .map(|position| format!("{position:?}").to_ascii_lowercase()),
    );
    lines
}
