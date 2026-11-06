//! The items of a screen tool's hint list, read from the shortcut tables:
//! every key and gesture with a hint that the tool (and, for Hexspan, the
//! mode; for Hexsnap, where its overlay stands) lists, its first chord, and
//! its words in the language shown. Esc leads, then the tool's main gesture,
//! then the other keys in table order, then the secondary gestures.
//! Hexsnap's list keeps its own order after Esc, its main gesture next,
//! shows every chord of a key (Page Up and Page Down together), says that
//! snapping is off while Ctrl is held, and that Enter records a held area.

// -- Crate Imports --
use super::hint_list::HintItem;
use crate::locale::{Catalog, TextKey};
use crate::screen_tools::{Mode, SnapStage};
use crate::shortcuts::{Hint, POINTER_KEYS, Scope, TOOL_KEYS, ToolScope};
use crate::ui::copy::{
    HINT_CANCEL, HINT_CAPTURE, HINT_CAPTURE_ALL_SCREENS, HINT_CAPTURE_SCREEN, HINT_CAPTURE_WINDOW, HINT_CHANGE_LEVEL,
    HINT_COPY, HINT_DRAW_AREA, HINT_LOUPE, HINT_MEASURE, HINT_MEASURE_BOX, HINT_MODE, HINT_MORE, HINT_MOVE, HINT_MOVE_AREA,
    HINT_MOVE_FAR, HINT_MOVE_FAR_SHORT, HINT_MOVE_SHORT, HINT_NEXT_MODE, HINT_PICK, HINT_PICK_MORE, HINT_RECORD, HINT_REFRESH,
    HINT_SELECT_TEXT, HINT_SKIP_SNAP, HINT_SMALLER_LARGER, HINT_SNAP, HINT_SNAP_OFF, HINT_TAKE_CONTROL, HINT_TAKE_WINDOW,
    KEY_SHIFT, KeyPart, combo_parts, layout_legend, pointer_part,
};

/// Which tool a list is for; Hexspan's list follows its mode, Hexsnap's
/// where its overlay stands and whether Ctrl is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum HintFor {
    Span(Mode),
    Pick,
    Snap { stage: SnapStage, control: bool },
}

/// Hexsnap's items in the order its list shows them, Esc first as in every
/// tool's.
const SNAP_ORDER: [&str; 16] = [
    "snap.cancel",
    "snap.click_window",
    "snap.click_control",
    "snap.click_whole_window",
    "snap.click_screen",
    "snap.click_all_screens",
    "snap.drag_text",
    "snap.wheel",
    "snap.level",
    "snap.drag",
    "snap.skip_snap",
    "snap.anchor",
    "snap.move",
    "snap.move_far",
    "snap.capture",
    "snap.next_mode",
];

impl HintFor {
    /// Whether this tool lists an entry heard by `scope` with `hint`.
    fn lists(self, scope: ToolScope, hint: &Hint) -> bool {
        match self {
            HintFor::Span(mode) => {
                matches!(scope, ToolScope::Span | ToolScope::Both) && (hint.modes.is_empty() || hint.modes.contains(&mode))
            }
            HintFor::Pick => matches!(scope, ToolScope::Pick | ToolScope::Both),
            HintFor::Snap { stage, .. } => scope == ToolScope::Snap && hint.stages.contains(&stage),
        }
    }

    /// How long a narrow list keeps `hint`: never dropped where it is kept.
    fn priority(self, hint: &Hint) -> u8 {
        match self {
            HintFor::Snap { stage, .. } if hint.kept.contains(&stage) => 0,
            _ => hint.priority,
        }
    }
}

/// The words of an entry's hint, and the short form a narrow list uses.
pub(super) fn words_of(id: &str) -> Option<(TextKey, Option<TextKey>)> {
    Some(match id {
        "tool.cancel" | "snap.cancel" => (HINT_CANCEL, None),
        "span.copy" | "pointer.click_copy" => (HINT_COPY, None),
        "tool.move" | "snap.move" => (HINT_MOVE, Some(HINT_MOVE_SHORT)),
        "tool.move_far" | "snap.move_far" => (HINT_MOVE_FAR, Some(HINT_MOVE_FAR_SHORT)),
        "span.next_mode" => (HINT_NEXT_MODE, Some(HINT_MODE)),
        "snap.next_mode" => (HINT_NEXT_MODE, None),
        "span.snap" => (HINT_SNAP, None),
        "span.loupe" => (HINT_LOUPE, None),
        "pointer.drag" => (HINT_MEASURE, None),
        "pointer.drag_box" => (HINT_MEASURE_BOX, Some(HINT_MEASURE)),
        "pointer.click_pick" => (HINT_PICK, None),
        "pointer.shift_click" => (HINT_PICK_MORE, Some(HINT_MORE)),
        "pick.refresh" => (HINT_REFRESH, None),
        "snap.click_window" => (HINT_TAKE_WINDOW, None),
        "snap.click_control" => (HINT_TAKE_CONTROL, None),
        "snap.click_whole_window" => (HINT_CAPTURE_WINDOW, None),
        "snap.click_screen" => (HINT_CAPTURE_SCREEN, None),
        "snap.click_all_screens" => (HINT_CAPTURE_ALL_SCREENS, None),
        "snap.drag_text" => (HINT_SELECT_TEXT, None),
        "snap.wheel" => (HINT_SMALLER_LARGER, None),
        "snap.level" => (HINT_CHANGE_LEVEL, None),
        "snap.drag" => (HINT_DRAW_AREA, None),
        "snap.skip_snap" => (HINT_SKIP_SNAP, None),
        "snap.anchor" => (HINT_MOVE_AREA, None),
        "snap.capture" => (HINT_CAPTURE, None),
        _ => return None,
    })
}

/// The hint list of `tool`, in the order it shows.
pub(in crate::ui) fn hint_items(tool: HintFor, catalog: &Catalog) -> Vec<HintItem<'_>> {
    let item = |id: &str, parts: Vec<KeyPart>, priority: u8| {
        let (label, short) = words_of(id)?;
        let held = matches!(tool, HintFor::Snap { control: true, .. }) && id == "snap.skip_snap";
        let records = matches!(tool, HintFor::Snap { stage: SnapStage::Held, .. }) && id == "snap.capture";
        let label = match (held, records) {
            (true, _) => HINT_SNAP_OFF,
            (false, true) => HINT_RECORD,
            (false, false) => label,
        };
        Some(HintItem { parts, label: catalog.text(label), short: short.map(|short| catalog.text(short)), priority })
    };
    let snap = matches!(tool, HintFor::Snap { .. });
    let mut ranked: Vec<(usize, HintItem<'_>)> = Vec::new();
    for def in &TOOL_KEYS {
        let (Scope::Tool(scope), Some(hint), Some(combo)) = (def.scope, def.hint, def.keys.first()) else {
            continue;
        };
        let combos = if snap { def.keys } else { std::slice::from_ref(combo) };
        let parts = combos.iter().flat_map(|combo| combo_parts(combo, catalog, &layout_legend)).collect();
        if let (true, Some(item)) = (tool.lists(scope, &hint), item(def.id, parts, tool.priority(&hint))) {
            ranked.push((rank(snap, def.id, hint.priority, (0, 20)), item));
        }
    }
    for key in &POINTER_KEYS {
        let Some(hint) = key.hint else {
            continue;
        };
        let shift = key.shift.then(|| KeyPart { text: catalog.text(KEY_SHIFT).to_owned(), pointer: None });
        let parts: Vec<KeyPart> = shift.into_iter().chain([pointer_part(key.pointer, catalog)]).collect();
        if let (true, Some(item)) = (tool.lists(key.scope, &hint), item(key.id, parts, tool.priority(&hint))) {
            ranked.push((rank(snap, key.id, hint.priority, (10, 30)), item));
        }
    }
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, item)| item).collect()
}

/// Where an item sorts: Hexsnap's by its place in its order; the others' by
/// `main` when never dropped, else by `rest`.
fn rank(snap: bool, id: &str, priority: u8, (main, rest): (usize, usize)) -> usize {
    match snap {
        true => SNAP_ORDER.iter().position(|known| *known == id).unwrap_or(SNAP_ORDER.len()),
        false if priority == 0 => main,
        false => rest,
    }
}
