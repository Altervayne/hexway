//! The items of a screen tool's hint list, read from the shortcut tables:
//! every key and gesture with a hint that the tool (and, for Hexspan, the
//! mode) lists, its first chord, and its words in the language shown. Esc
//! leads, then the tool's main gesture, then the other keys in table order,
//! then the secondary gestures.

// -- Crate Imports --
use super::hint_list::HintItem;
use crate::locale::{Catalog, TextKey};
use crate::screen_tools::Mode;
use crate::shortcuts::{POINTER_KEYS, Scope, TOOL_KEYS, ToolScope};
use crate::ui::copy::{
    HINT_CANCEL, HINT_COPY, HINT_LOUPE, HINT_MEASURE, HINT_MEASURE_BOX, HINT_MODE, HINT_MORE, HINT_MOVE, HINT_MOVE_FAR,
    HINT_MOVE_FAR_SHORT, HINT_MOVE_SHORT, HINT_NEXT_MODE, HINT_PICK, HINT_PICK_MORE, HINT_REFRESH, HINT_SNAP, KEY_SHIFT,
    KeyPart, combo_parts, layout_legend, pointer_part,
};

/// Which tool a list is for; Hexspan's list follows its mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum HintFor {
    Span(Mode),
    Pick,
}

impl HintFor {
    /// Whether this tool lists an entry heard by `scope`, shown in `modes`
    /// (every mode when empty).
    fn lists(self, scope: ToolScope, modes: &[Mode]) -> bool {
        match self {
            HintFor::Span(mode) => {
                matches!(scope, ToolScope::Span | ToolScope::Both) && (modes.is_empty() || modes.contains(&mode))
            }
            HintFor::Pick => matches!(scope, ToolScope::Pick | ToolScope::Both),
        }
    }
}

/// The words of an entry's hint, and the short form a narrow list uses.
pub(super) fn words_of(id: &str) -> Option<(TextKey, Option<TextKey>)> {
    Some(match id {
        "tool.cancel" => (HINT_CANCEL, None),
        "span.copy" | "pointer.click_copy" => (HINT_COPY, None),
        "tool.move" => (HINT_MOVE, Some(HINT_MOVE_SHORT)),
        "tool.move_far" => (HINT_MOVE_FAR, Some(HINT_MOVE_FAR_SHORT)),
        "span.next_mode" => (HINT_NEXT_MODE, Some(HINT_MODE)),
        "span.snap" => (HINT_SNAP, None),
        "span.loupe" => (HINT_LOUPE, None),
        "pointer.drag" => (HINT_MEASURE, None),
        "pointer.drag_box" => (HINT_MEASURE_BOX, Some(HINT_MEASURE)),
        "pointer.click_pick" => (HINT_PICK, None),
        "pointer.shift_click" => (HINT_PICK_MORE, Some(HINT_MORE)),
        "pick.refresh" => (HINT_REFRESH, None),
        _ => return None,
    })
}

/// The hint list of `tool`, in the order it shows.
pub(in crate::ui) fn hint_items(tool: HintFor, catalog: &Catalog) -> Vec<HintItem<'_>> {
    let item = |id: &str, parts: Vec<KeyPart>, priority: u8| {
        let (label, short) = words_of(id)?;
        Some(HintItem { parts, label: catalog.text(label), short: short.map(|short| catalog.text(short)), priority })
    };
    let mut ranked: Vec<(u8, HintItem<'_>)> = Vec::new();
    for def in &TOOL_KEYS {
        let (Scope::Tool(scope), Some(hint), Some(combo)) = (def.scope, def.hint, def.keys.first()) else {
            continue;
        };
        let parts = combo_parts(combo, catalog, &layout_legend);
        if let (true, Some(item)) = (tool.lists(scope, hint.modes), item(def.id, parts, hint.priority)) {
            ranked.push((if hint.priority == 0 { 0 } else { 20 }, item));
        }
    }
    for key in &POINTER_KEYS {
        let Some(hint) = key.hint else {
            continue;
        };
        let shift = key.shift.then(|| KeyPart { text: catalog.text(KEY_SHIFT).to_owned(), pointer: None });
        let parts: Vec<KeyPart> = shift.into_iter().chain([pointer_part(key.pointer, catalog)]).collect();
        if let (true, Some(item)) = (tool.lists(key.scope, hint.modes), item(key.id, parts, hint.priority)) {
            ranked.push((if hint.priority == 0 { 10 } else { 30 }, item));
        }
    }
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, item)| item).collect()
}
