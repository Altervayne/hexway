//! The mouse gestures the list shows beside the keys: what each does, its
//! chips (the mouse's picture and word, with Shift before it where it is
//! held), and the words a search finds it by in both languages.

// -- Crate Imports --
use super::keys::catalogs;
use super::line::{LineSource, ShortcutLine};
use crate::locale::{Catalog, TextKey, folded_text};
use crate::shortcuts::{PointerKey, pointer_by_id};
use crate::ui::copy::{KEY_SHIFT, KeyPart, pointer_part};

/// What a gesture does, by its id in the tables.
const POINTER_WORDS: [(&str, TextKey); 14] = [
    ("pointer.click_copy", TextKey::new("settings.shortcut_list.pointer_click_copy")),
    ("pointer.drag", TextKey::new("settings.shortcut_list.pointer_drag")),
    ("pointer.drag_box", TextKey::new("settings.shortcut_list.pointer_drag_box")),
    ("pointer.click_pick", TextKey::new("settings.shortcut_list.pointer_click_pick")),
    ("pointer.shift_click", TextKey::new("settings.shortcut_list.pointer_shift_click")),
    ("pointer.wheel", TextKey::new("settings.shortcut_list.pointer_wheel")),
    ("snap.click_window", TextKey::new("settings.shortcut_list.snap_click_window")),
    ("snap.click_control", TextKey::new("settings.shortcut_list.snap_click_control")),
    ("snap.click_whole_window", TextKey::new("settings.shortcut_list.snap_click_whole_window")),
    ("snap.click_screen", TextKey::new("settings.shortcut_list.snap_click_screen")),
    ("snap.click_all_screens", TextKey::new("settings.shortcut_list.snap_click_all_screens")),
    ("snap.drag_text", TextKey::new("settings.shortcut_list.snap_drag_text")),
    ("snap.wheel", TextKey::new("settings.shortcut_list.snap_wheel")),
    ("snap.drag", TextKey::new("settings.shortcut_list.snap_drag")),
];

/// The words of the gesture `id` names.
pub(super) fn pointer_label(id: &str) -> Option<TextKey> {
    POINTER_WORDS.iter().find(|(known, _)| *known == id).map(|(_, label)| *label)
}

/// The gesture a line is, when it is one.
pub(in crate::ui) fn pointer_of(line: &ShortcutLine) -> Option<&'static PointerKey> {
    match &line.source {
        LineSource::Table(id) => pointer_by_id(id),
        _ => None,
    }
}

/// The chips of `key`: Shift first when it is held, then the gesture.
pub(in crate::ui) fn pointer_parts(key: &PointerKey, catalog: &Catalog) -> Vec<KeyPart> {
    let shift = key.shift.then(|| KeyPart { text: catalog.text(KEY_SHIFT).to_owned(), pointer: None });
    shift.into_iter().chain([pointer_part(key.pointer, catalog)]).collect()
}

/// Every word `key` goes by in the language shown, English and French,
/// folded, for search to find it by.
pub(super) fn pointer_search_words(key: &PointerKey, shown: &Catalog) -> String {
    let words: Vec<String> =
        catalogs(shown).iter().flat_map(|catalog| pointer_parts(key, catalog)).map(|part| part.text).collect();
    folded_text(&words.join(" "))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{POINTER_WORDS, pointer_label, pointer_parts, pointer_search_words};
    use crate::locale::Catalog;
    use crate::shortcuts::POINTER_KEYS;

    #[test]
    fn every_gesture_has_words_in_both_languages_and_chips_with_the_mouse() {
        for key in &POINTER_KEYS {
            let label = pointer_label(key.id).unwrap_or_else(|| panic!("{} has no words", key.id));
            for tag in ["en", "fr"] {
                let catalog = Catalog::bundled(tag).expect("bundled");
                assert!(!catalog.text(label).is_empty() && catalog.text(label) != label.key(), "{tag} {}", key.id);
                let parts = pointer_parts(key, catalog);
                assert_eq!(parts.len(), 1 + usize::from(key.shift));
                assert!(parts.last().is_some_and(|last| last.pointer.is_some()), "the gesture ends the chord");
            }
        }
        assert_eq!(POINTER_WORDS.len(), POINTER_KEYS.len());
    }

    #[test]
    fn the_list_shows_the_gestures_under_their_tools_and_search_finds_them_by_their_words() {
        use crate::ui::settings::shortcut_list::line::{LineSource, LineState, ListGroup, ShortcutLine};
        use crate::ui::settings::shortcut_list::list_tests::{asking, shown};
        let mut model = crate::ui::settings::test_model::model();
        for key in &POINTER_KEYS {
            let group = match key.scope {
                crate::shortcuts::ToolScope::Snap => ListGroup::Hexsnap,
                _ if key.id.contains("pick") || key.id.contains("wheel") => ListGroup::Hexpick,
                _ => ListGroup::Hexspan,
            };
            model.shortcuts.lines.push(ShortcutLine { group, source: LineSource::Table(key.id), state: LineState::Working });
        }
        let english = Catalog::english();
        let french = Catalog::bundled("fr").expect("bundled");
        for (query, expected) in [("drag", "Measure a line"), ("molette", "Zoom the loupe"), ("glisser", "Measure a box")] {
            let found = shown(&model, &asking(query), english);
            assert!(found.contains(&expected.to_owned()), "{query}: {found:?}");
        }
        let found = shown(&model, &asking("clic"), french);
        assert!(found.iter().any(|label| label.starts_with("Pr\u{e9}lever la couleur")), "{found:?}");
    }

    #[test]
    fn a_gesture_is_found_by_its_word_in_either_language() {
        let english = Catalog::english();
        let find = |id: &str| POINTER_KEYS.iter().find(|key| key.id == id).expect("listed");
        let click = pointer_search_words(find("pointer.click_pick"), english);
        assert!(click.contains("click") && click.contains("clic"), "{click}");
        let drag = pointer_search_words(find("pointer.drag"), english);
        assert!(drag.contains("drag") && drag.contains("glisser"), "{drag}");
        let wheel = pointer_search_words(find("pointer.wheel"), english);
        assert!(wheel.contains("wheel") && wheel.contains("molette"), "{wheel}");
        let more = pointer_search_words(find("pointer.shift_click"), english);
        assert!(more.contains("shift") && more.contains("maj"), "{more}");
    }
}
