//! The text model: editing around the caret, the ranged selection, words
//! (accented letters, separate marks and emoji of several characters kept
//! whole), the clipboard keys through a fake clipboard, and the field's
//! menu.

// -- Crate Imports --
use super::text_edit::TextEdit;
use super::text_keys::{ClipboardWish, TextCommand, first_line, pasted_line, text_command};
use super::text_menu::{TextMenuRow, text_menu_rows};
use crate::ui::start::{StartKey, StartModifiers};

fn typed(text: &str) -> TextEdit {
    let mut query = TextEdit::default();
    query.insert(text);
    query
}

fn key(key: StartKey, control: bool, shift: bool) -> TextCommand {
    let modifiers = StartModifiers {
        control,
        shift,
        alt: false,
    };
    text_command(key, modifiers).expect("a field key")
}

/// A clipboard the tests own: what Copy and Cut put, and what Paste reads.
#[derive(Default)]
struct FakeClipboard {
    held: Option<String>,
}

impl FakeClipboard {
    /// Do `command` to `edit`, carrying out what it asks of the clipboard.
    fn run(&mut self, edit: &mut TextEdit, command: TextCommand) -> bool {
        let applied = edit.apply(command);
        match applied.clipboard {
            ClipboardWish::None => applied.changed,
            ClipboardWish::Put(text) => {
                self.held = Some(text);
                applied.changed
            }
            ClipboardWish::Fetch => match self.held.clone() {
                Some(text) => edit.insert(&text),
                None => false,
            },
        }
    }
}

#[test]
fn undo_takes_the_last_change_back_and_a_second_puts_it_again() {
    let mut query = typed("cat");
    assert!(query.backspace());
    assert_eq!(query.text(), "ca");
    assert!(query.undo());
    assert_eq!(query.text(), "cat");
    assert!(query.undo());
    assert_eq!(query.text(), "ca");
    assert!(!TextEdit::with_text("40").undo(), "a field opens with nothing to undo");
}

#[test]
fn select_all_then_backspace_clears_and_typing_replaces() {
    let mut query = typed("brow");
    assert!(query.select_all());
    assert!(query.selects_all());
    assert!(query.backspace());
    assert!(query.is_empty());
    let mut query = typed("brow");
    query.select_all();
    query.insert("x");
    assert_eq!(query.text(), "x");
    assert_eq!(query.selection(), None);
}

#[test]
fn the_caret_moves_and_edits_around_it_by_character() {
    let mut query = typed("caf\u{E9}s");
    assert!(query.move_caret(-1));
    assert_eq!(query.caret(), 4);
    assert!(query.backspace());
    assert_eq!(query.text(), "cafs");
    assert!(query.place_caret(0, false));
    assert!(!query.backspace());
    assert!(query.delete());
    assert_eq!(query.text(), "afs");
    assert!(!query.move_caret(-1));
    query.insert("b");
    assert_eq!(query.text(), "bafs");
}

#[test]
fn a_backspace_on_an_empty_query_changes_nothing() {
    let mut query = TextEdit::default();
    assert!(!query.backspace());
    assert!(!query.delete());
    assert!(!query.select_all());
    assert!(!query.insert("\u{7}"));
}

#[test]
fn shift_with_the_arrows_home_and_end_stretches_a_selection_from_its_anchor() {
    let mut field = typed("hexway bar");
    field.apply(key(StartKey::Home, false, false));
    field.apply(key(StartKey::Right, false, true));
    field.apply(key(StartKey::Right, false, true));
    assert_eq!(field.selected_text(), "he");
    field.apply(key(StartKey::End, false, true));
    assert_eq!(field.selected_text(), "hexway bar");
    field.apply(key(StartKey::Home, false, true));
    assert_eq!(field.selection(), None, "back over the anchor selects nothing");
    field.apply(key(StartKey::Right, true, true));
    assert_eq!(field.selected_text(), "hexway ");
    // A plain arrow ends the selection at the side it moves toward.
    field.apply(key(StartKey::Left, false, false));
    assert_eq!((field.caret(), field.selection()), (0, None));
}

#[test]
fn typing_replaces_a_ranged_selection_and_a_cap_counts_what_it_frees() {
    let mut field = typed("abcdef");
    field.place_caret(1, false);
    field.place_caret(4, true);
    assert!(field.insert_within("XYZW", 6));
    assert_eq!(field.text(), "aXYZef", "the three selected make room for three");
    let mut capped = typed("abcdef");
    capped.place_caret(1, false);
    capped.place_caret(4, true);
    assert!(capped.insert_within("XYZW", 5));
    assert_eq!(capped.text(), "aXYef");
}

#[test]
fn ctrl_with_the_arrows_jumps_words_and_runs_of_symbols() {
    let mut field = typed("caf\u{E9} na\u{EF}ve, ok");
    field.apply(key(StartKey::Home, false, false));
    field.apply(key(StartKey::Right, true, false));
    assert_eq!(field.caret(), 5, "past \"caf\u{E9}\" and its space");
    field.apply(key(StartKey::Right, true, false));
    assert_eq!(field.caret(), 10, "\"na\u{EF}ve\" stops at the comma");
    field.apply(key(StartKey::Right, true, false));
    assert_eq!(field.caret(), 12);
    field.apply(key(StartKey::Left, true, false));
    assert_eq!(field.caret(), 10);
    field.apply(key(StartKey::Left, true, false));
    assert_eq!(field.caret(), 5);
}

#[test]
fn a_separate_accent_and_an_emoji_of_several_characters_stay_whole() {
    // "e" followed by a combining acute, then a space, then a woman
    // technologist (woman, joiner, laptop), then a thumbs up with a skin tone.
    let text = "cafe\u{301} \u{1F469}\u{200D}\u{1F4BB}\u{1F44D}\u{1F3FD} x";
    let mut field = typed(text);
    field.apply(key(StartKey::Home, false, false));
    field.apply(key(StartKey::Right, true, false));
    assert_eq!(field.caret(), 6, "the mark stays with its word");
    field.apply(key(StartKey::Right, true, false));
    assert_eq!(field.caret(), 12, "the emoji run is one stop");
    field.apply(key(StartKey::Backspace, true, false));
    assert_eq!(field.text(), "cafe\u{301} x", "Ctrl+Backspace takes the emoji whole");
    let mut word = typed(text);
    assert!(word.select_run_at(2));
    assert_eq!(word.selected_text(), "cafe\u{301}");
}

#[test]
fn ctrl_backspace_and_ctrl_delete_take_a_word() {
    let mut field = typed("open the door");
    field.apply(key(StartKey::Backspace, true, false));
    assert_eq!(field.text(), "open the ");
    field.place_caret(0, false);
    field.apply(key(StartKey::Delete, true, false));
    assert_eq!(field.text(), "the ");
    assert!(field.undo());
    assert_eq!(field.text(), "open the ");
}

#[test]
fn copy_cut_and_paste_go_through_the_clipboard() {
    let mut clipboard = FakeClipboard::default();
    let mut field = typed("north star");
    field.place_caret(0, false);
    field.place_caret(5, true);
    assert!(!clipboard.run(&mut field, key(StartKey::Copy, true, false)));
    assert_eq!(clipboard.held.as_deref(), Some("north"));
    assert_eq!(field.text(), "north star", "Copy leaves the text");
    field.place_caret(6, false);
    field.place_caret(10, true);
    assert!(clipboard.run(&mut field, key(StartKey::Cut, true, false)));
    assert_eq!((field.text(), clipboard.held.as_deref()), ("north ", Some("star")));
    field.place_caret(0, false);
    assert!(clipboard.run(&mut field, key(StartKey::Paste, true, false)));
    assert_eq!(field.text(), "starnorth ");
    let mut empty = FakeClipboard::default();
    assert!(!empty.run(&mut typed("x"), key(StartKey::Copy, true, false)));
    assert_eq!(empty.held, None, "nothing selected copies nothing");
}

#[test]
fn plain_arrows_backspace_and_delete_step_over_a_whole_cluster() {
    // "cafe" with a separate acute accent: the accent goes with its letter.
    let mut accented = typed("cafe\u{301}");
    assert!(accented.move_caret(-1));
    assert_eq!(accented.caret(), 3, "before the e, never between it and its mark");
    accented.place_caret(5, false);
    assert!(accented.backspace());
    assert_eq!(accented.text(), "caf");
    // A woman technologist (woman, joiner, laptop) and a thumbs up with a
    // skin tone, then a heart with its emoji variation selector.
    let emoji = "a\u{1F469}\u{200D}\u{1F4BB}\u{1F44D}\u{1F3FD}\u{2764}\u{FE0F}b";
    let mut field = typed(emoji);
    field.place_caret(1, false);
    field.apply(key(StartKey::Right, false, false));
    assert_eq!(field.caret(), 4, "past the whole technologist");
    field.apply(key(StartKey::Right, false, true));
    assert_eq!(field.selected_text(), "\u{1F44D}\u{1F3FD}");
    field.place_caret(6, false);
    assert!(field.delete());
    assert_eq!(field.text(), "a\u{1F469}\u{200D}\u{1F4BB}\u{1F44D}\u{1F3FD}b", "the heart and its selector go together");
    field.place_caret(4, false);
    assert!(field.backspace());
    assert_eq!(field.text(), "a\u{1F44D}\u{1F3FD}b");
}

#[test]
fn ctrl_y_puts_back_only_what_ctrl_z_took() {
    let mut field = typed("dock");
    assert!(!field.redo(), "nothing was taken back");
    field.backspace();
    assert!(field.undo());
    assert_eq!(field.text(), "dock");
    assert!(field.redo());
    assert_eq!(field.text(), "doc");
    assert!(!field.redo());
}

#[test]
fn a_paste_becomes_one_line() {
    assert_eq!(pasted_line("  first\r\nsecond\n\n third  "), "first second third");
    assert_eq!(first_line("Lena\r\nDouay"), "Lena");
    assert_eq!(first_line("\n"), "");
}

#[test]
fn the_menu_offers_each_row_only_when_it_does_something() {
    let offered = |edit: &TextEdit| -> Vec<TextMenuRow> {
        text_menu_rows(edit).into_iter().filter(|(_, on)| *on).map(|(row, _)| row).collect()
    };
    assert_eq!(offered(&TextEdit::default()), [TextMenuRow::Paste]);
    let mut field = TextEdit::with_text("dock");
    assert_eq!(
        offered(&field),
        [TextMenuRow::Cut, TextMenuRow::Copy, TextMenuRow::Paste, TextMenuRow::Delete]
    );
    let delete = TextMenuRow::Delete.command();
    field.apply(delete);
    assert!(field.is_empty());
    assert_eq!(offered(&field), [TextMenuRow::Undo, TextMenuRow::Paste]);
    field.apply(TextMenuRow::Undo.command());
    field.place_caret(2, false);
    assert!(offered(&field).contains(&TextMenuRow::SelectAll));
    assert_eq!(TextMenuRow::Copy.command(), TextCommand::Copy);
    let words = |catalog: &crate::locale::Catalog| -> Vec<String> {
        TextMenuRow::ALL.iter().map(|row| catalog.text(row.label()).to_owned()).collect()
    };
    assert_eq!(words(crate::locale::Catalog::english()), ["Undo", "Cut", "Copy", "Paste", "Delete", "Select all"]);
    assert_eq!(
        words(crate::locale::Catalog::bundled("fr").expect("French")),
        ["Annuler", "Couper", "Copier", "Coller", "Supprimer", "Tout s\u{E9}lectionner"]
    );
}
