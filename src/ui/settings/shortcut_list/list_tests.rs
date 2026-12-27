//! The Keyboard page's list: each state said in its own words, the search by
//! label, owner, help and key names in both languages without accents, a
//! chord typed however it is written, the filters, and the calm lines for an
//! empty list. Its helpers serve the layout and Find by keys tests.

// -- Crate Imports --
use super::entry::{entries, row_id_of, words_of};
use super::layout::ListBlock;
use super::line::{LineSource, ListGroup, ShortcutLine};
use super::sample_tests::sample_lines;
use super::search::visible;
use super::state::{Filter, ListState};
use super::status::{Badge, Tone, row_status};
use crate::config::{HotkeyChord, HotkeyKey, HotkeySetting};
use crate::locale::Catalog;
use crate::render::{LogicalSize, TextStyle};
use crate::ui::settings::geometry::{Regions, SETTINGS_SIZE};
use crate::ui::settings::layout::{Block, ContentLayout, LayoutInput, lay_out};
use crate::ui::settings::model::SettingsModel;
use crate::ui::settings::outcome::HotkeyTarget;
use crate::ui::settings::pages::Page;
use crate::ui::settings::test_model::model;
use crate::ui::settings::ShortcutsModel;

pub(super) fn index_of(lines: &[ShortcutLine], wanted: impl Fn(&ShortcutLine) -> bool) -> usize {
    lines.iter().position(wanted).expect("the fixture has the line")
}

pub(super) fn target_index(lines: &[ShortcutLine], target: &HotkeyTarget) -> usize {
    index_of(lines, |line| line.target() == Some(target))
}

fn table_index(lines: &[ShortcutLine], id: &str, group: ListGroup) -> usize {
    index_of(lines, |line| line.group == group && matches!(line.source, LineSource::Table(key) if key == id))
}

/// The labels the list shows under `state`, in the language of `catalog`.
pub(super) fn shown(model: &SettingsModel, state: &ListState, catalog: &Catalog) -> Vec<String> {
    let all = entries(model, catalog);
    visible(&all, state, catalog).iter().map(|entry| words_of(model, row_id_of(model, entry.index), catalog).0).collect()
}

pub(super) fn asking(query: &str) -> ListState {
    ListState { query: query.to_owned(), ..ListState::default() }
}

/// The sample, with the morning routine on Ctrl+Alt+M.
pub(super) fn morning_on_alt() -> SettingsModel {
    let mut model = model();
    let at = target_index(&model.shortcuts.lines, &HotkeyTarget::Routine("morning".to_owned()));
    let alt = HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Letter(b'M') };
    if let LineSource::Hotkey { hotkey, .. } = &mut model.shortcuts.lines[at].source {
        *hotkey = HotkeySetting::Chord(alt);
    }
    model
}

/// The Keyboard page in `catalog` at `size`, measured by `measure`.
pub(super) fn lay_out_keyboard(
    model: &SettingsModel,
    catalog: &Catalog,
    size: LogicalSize,
    measure: &dyn Fn(&str, TextStyle) -> f32,
) -> ContentLayout {
    let regions = Regions::of(size);
    lay_out(&LayoutInput {
        model,
        page: Page::Keyboard,
        search: None,
        column_left: regions.column_left,
        column_width: regions.column_width,
        confirming: None,
        sheet: None,
        note: None,
        recording: None,
        band_menu: false,
        screen: 0,
        measure,
        catalog,
    })
}

/// The Keyboard page measured by a flat seven DIPs a character.
pub(super) fn keyboard(model: &SettingsModel, catalog: &Catalog) -> ContentLayout {
    lay_out_keyboard(model, catalog, SETTINGS_SIZE, &|text: &str, _| text.chars().count() as f32 * 7.0)
}

pub(super) fn pieces(layout: &ContentLayout) -> Vec<&ListBlock> {
    layout
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Shortcuts(piece) => Some(piece),
            _ => None,
        })
        .collect()
}

#[test]
fn each_state_is_said_in_its_tone_with_its_tag_and_names_the_other_shortcut() {
    let model = model();
    let lines = &model.shortcuts.lines;
    let english = Catalog::english();
    let status = |index: usize| row_status(&model, row_id_of(&model, index), Page::Keyboard, english);
    let said = |index: usize| status(index).map(|status| (status.tone, status.text, status.badge));
    let not_working = Some(Badge { text: "Not working".to_owned(), critical: true });
    let inactive = Some(Badge { text: "Inactive".to_owned(), critical: false });
    let at = |target: HotkeyTarget| target_index(lines, &target);
    let routine = |id: &str| at(HotkeyTarget::Routine(id.to_owned()));
    let text = |tone, text: &str, badge| Some((tone, text.to_owned(), badge));
    assert_eq!(
        said(at(HotkeyTarget::Quiet)),
        text(Tone::Critical, "Not working: another app holds Ctrl+Shift+C.", not_working.clone())
    );
    let tray = "Hexway does not hold the tray, so Ctrl+Shift+T waits. No other shortcut can take it.";
    assert_eq!(said(at(HotkeyTarget::Tray)), text(Tone::Reason, tray, inactive.clone()));
    let kept = "Same shortcut as Routine: Music. This one works, the other does not.";
    assert_eq!(said(at(HotkeyTarget::Measure)), text(Tone::Warning, kept, None));
    let lost = "Not working: Hexspan: Measure already has Ctrl+Shift+K.";
    assert_eq!(said(routine("music")), text(Tone::Critical, lost, not_working.clone()));
    let waits = "This routine cannot run yet: add a step. Ctrl+Shift+D stays reserved.";
    assert_eq!(said(routine("close")), text(Tone::Reason, waits, inactive));
    let refused = "Not working: Windows refused Ctrl+Shift+H (error 1409).";
    assert_eq!(said(routine("share")), text(Tone::Critical, refused, not_working));
    assert_eq!(said(routine("later")), text(Tone::Reason, "Asking Windows for Ctrl+Shift+L...", None));
    let copy = table_index(lines, "span.copy", ListGroup::Hexspan);
    let shadowed = "Shadowed: Quiet mode takes Ctrl+C in every app, so this key never reaches the tool.";
    assert_eq!(said(copy), text(Tone::Warning, shadowed, None));
    for working in [HotkeyTarget::Start, HotkeyTarget::PutBack, HotkeyTarget::Pick] {
        assert!(status(at(working)).is_none());
    }
    let french = Catalog::bundled("fr").expect("French is bundled");
    let quiet = row_status(&model, row_id_of(&model, at(HotkeyTarget::Quiet)), Page::Keyboard, french).expect("a state");
    assert_eq!(quiet.text, "Ne fonctionne pas\u{a0}: une autre application utilise Ctrl+Maj+C.");
}

#[test]
fn search_finds_by_label_group_help_and_key_names_in_both_languages_without_accents() {
    let model = model();
    let english = Catalog::english();
    let found = |query: &str| shown(&model, &asking(query), english);
    assert_eq!(found("quiet"), ["Quiet mode shortcut"]);
    let hexspan = found("hexspan");
    assert!(hexspan.contains(&"Measure shortcut".to_owned()) && hexspan.contains(&"Snap to edges".to_owned()), "{hexspan:?}");
    assert!(!hexspan.contains(&"Pick the colour".to_owned()));
    let by_help = found("frozen screen");
    assert!(by_help.contains(&"Pick colour shortcut".to_owned()) && by_help.contains(&"Measure shortcut".to_owned()));
    for query in ["echap", "escape", "esc"] {
        let escapes = found(query);
        assert!(escapes.contains(&"Cancel and close the tool".to_owned()), "{query}: {escapes:?}");
        assert!(escapes.contains(&"Clear the search, then close Start".to_owned()), "{query}: {escapes:?}");
    }
    let arrows = found("fleches");
    assert!(arrows.contains(&"Move the pointer 1 px".to_owned()) && arrows.contains(&"Move a tile in edit mode".to_owned()), "{arrows:?}");
    let shifted = found("maj");
    assert!(shifted.contains(&"Move the pointer 10 px".to_owned()) && shifted.contains(&"Quiet mode shortcut".to_owned()), "{shifted:?}");
    let french = Catalog::bundled("fr").expect("French is bundled");
    assert!(shown(&model, &asking("\u{c9}chap"), french).contains(&"Annuler et fermer l'outil".to_owned()));
    assert!(shown(&model, &asking("echap"), french).contains(&"Annuler et fermer l'outil".to_owned()));
    assert!(shown(&model, &asking("routines"), french).contains(&"Work".to_owned()));
    assert!(found("zzz").is_empty());
}

#[test]
fn a_typed_chord_finds_the_shortcuts_on_those_keys_however_it_is_written() {
    let model = morning_on_alt();
    let english = Catalog::english();
    for query in ["ctrl alt m", "Ctrl + Alt + M", "ctrl+alt+m", "CTRL ALT M", "control alt m"] {
        assert_eq!(shown(&model, &asking(query), english), ["Morning"], "{query}");
    }
    assert_eq!(shown(&model, &asking("ctrl shift m"), english), Vec::<String>::new(), "no one has Ctrl+Shift+M");
    let alt = shown(&model, &asking("alt"), english);
    for expected in ["Morning", "Back", "Forward", "Move a tile in edit mode"] {
        assert!(alt.contains(&expected.to_owned()), "{expected} in {alt:?}");
    }
    assert!(!alt.contains(&"Quiet mode shortcut".to_owned()));
    let arrow = shown(&model, &asking("alt shift left"), english);
    assert_eq!(arrow, ["Move a tile in edit mode"], "the arrows are one key: a press of Left answers it");
}

#[test]
fn the_filters_keep_what_can_be_changed_and_what_needs_attention() {
    let model = model();
    let english = Catalog::english();
    let changeable = shown(&model, &ListState { filter: Filter::CanChange, ..ListState::default() }, english);
    assert_eq!(changeable.len(), 14, "the fourteen shortcuts a setting holds: {changeable:?}");
    assert!(changeable.contains(&"Morning".to_owned()) && !changeable.contains(&"Back".to_owned()));
    let attention = shown(&model, &ListState { filter: Filter::NeedsAttention, ..ListState::default() }, english);
    let expected = ["Quiet mode shortcut", "Measure shortcut", "Music", "Share screen setup", "Copy the measurement"];
    assert_eq!(attention, expected, "a clash on both rows, a refusal, a shadowed key; a wait is by design");
    let mut unset = model.clone();
    let start = target_index(&unset.shortcuts.lines, &HotkeyTarget::Start);
    if let LineSource::Hotkey { hotkey, .. } = &mut unset.shortcuts.lines[start].source {
        *hotkey = HotkeySetting::Off;
    }
    let state = ListState { filter: Filter::NeedsAttention, ..ListState::default() };
    assert!(shown(&unset, &state, english).contains(&"Open Start".to_owned()), "Start without a shortcut");
    let both = ListState { filter: Filter::CanChange, query: "routine".to_owned(), ..ListState::default() };
    let routines = ["Work", "Music", "Morning", "Close the day", "Share screen setup", "Later"];
    assert_eq!(shown(&model, &both, english), routines, "search and filter combine");
}

#[test]
fn an_empty_list_says_why_in_one_calm_line() {
    let english = Catalog::english();
    let mut none = model();
    none.shortcuts.keep_view(asking("zzz"));
    let layout = keyboard(&none, english);
    let empty = pieces(&layout).into_iter().find_map(|piece| match piece {
        ListBlock::Empty { title, clear, .. } => Some((title.clone(), clear.is_some())),
        _ => None,
    });
    assert_eq!(empty, Some(("No shortcut matches \"zzz\".".to_owned(), true)));
    assert!(!layout.blocks.iter().any(|block| matches!(block, Block::Group { .. })), "no heading is drawn for nothing");
    let mut calm = model();
    calm.shortcuts = ShortcutsModel::new(sample_lines().into_iter().take(1).collect());
    calm.shortcuts.keep_view(ListState { filter: Filter::NeedsAttention, ..ListState::default() });
    let layout = keyboard(&calm, english);
    let empty = pieces(&layout).into_iter().find_map(|piece| match piece {
        ListBlock::Empty { title, detail, clear, .. } => Some((title.clone(), detail.clone(), clear.is_some())),
        _ => None,
    });
    let note = "Every shortcut that can work is working.".to_owned();
    assert_eq!(empty, Some(("Nothing needs attention.".to_owned(), Some(note), false)));
}
