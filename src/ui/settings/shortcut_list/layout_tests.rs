//! The Keyboard page laid out: each owner in its group, a label before the
//! keys heard while a window or tool is open, a shortcut with a row of its
//! own drawn as that row, the settings that stay below the list, and every
//! label and state line fitting its row in every language at both widths.

// -- Crate Imports --
use super::entry::{line_of, row_id_of};
use super::layout::ListBlock;
use super::line::{LineSource, LineState, ListGroup, ShortcutLine};
use super::list_tests::{keyboard, lay_out_keyboard, pieces};
use crate::config::HotkeySetting;
use crate::locale::Catalog;
use crate::render::TextStyle;
use crate::ui::settings::geometry::{SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use crate::ui::settings::layout::Block;
use crate::ui::settings::model::HiveHotkey;
use crate::ui::settings::outcome::HotkeyTarget;
use crate::ui::settings::rows::RowId;
use crate::ui::settings::test_model::model;

fn titles(layout: &crate::ui::settings::layout::ContentLayout) -> Vec<&str> {
    layout
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Group { title, .. } => Some(title.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_page_lists_each_owner_in_its_group_with_a_label_before_the_keys_heard_while_open() {
    let layout = keyboard(&model(), Catalog::english());
    let shown = titles(&layout);
    let owners = ["Hexway", "Start", "Hives", "Routines", "Hexspan", "Hexpick", "Hexsnap", "Hexboard", "Settings and editors", "Converter"];
    assert_eq!(shown[..owners.len()], owners);
    let subs: Vec<&str> = pieces(&layout)
        .into_iter()
        .filter_map(|piece| match piece {
            ListBlock::Sub { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let tool = "While the tool is open";
    let converter = "While the converter is open";
    assert_eq!(subs, ["While Start is open", tool, tool, tool, converter], "Hexspan's, Hexpick's and Hexsnap's keys, then the converter's");
    let ids: Vec<RowId> = layout
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Row(row) => Some(row.spec.id),
            _ => None,
        })
        .collect();
    for own in [RowId::StartHotkey, RowId::QuietHotkey, RowId::TrayHotkey, RowId::PutBackHotkey, RowId::MeasureHotkey, RowId::PickHotkey] {
        assert!(ids.contains(&own), "{own:?} is drawn as the settings' own row");
    }
    let of_the_list = ids.iter().filter(|id| matches!(id, RowId::Shortcut(_))).count();
    assert!(of_the_list > 12, "a routine and every fixed key are rows of the list");
}

#[test]
fn the_windows_key_group_and_the_hive_note_stay_below_the_list_until_it_is_narrowed() {
    let mut no_hive = model();
    no_hive.hive_hotkeys.clear();
    let layout = keyboard(&no_hive, Catalog::english());
    for kept in [RowId::WinKeyStart, RowId::WinKeyShortcuts, RowId::LeaveWinKeyTo, RowId::HiveHotkeysEmpty] {
        assert!(layout.row(kept).is_some(), "{kept:?}");
    }
    assert!(keyboard(&model(), Catalog::english()).row(RowId::HiveHotkeysEmpty).is_none(), "a hive makes the note go");
    let mut narrowed = model();
    narrowed.shortcuts.keep_view(super::list_tests::asking("quiet"));
    let layout = keyboard(&narrowed, Catalog::english());
    assert!(layout.row(RowId::WinKeyStart).is_none() && layout.row(RowId::HiveHotkeysEmpty).is_none());
}

#[test]
fn a_hive_s_shortcut_is_the_settings_own_row_for_that_hive() {
    let mut model = model();
    model.hive_hotkeys = vec![
        HiveHotkey { id: "work".to_owned(), name: "Work".to_owned(), hotkey: HotkeySetting::Off },
        HiveHotkey { id: "mail".to_owned(), name: "Mail".to_owned(), hotkey: HotkeySetting::Off },
    ];
    let hive = |id: &str| ShortcutLine {
        group: ListGroup::Hives,
        source: LineSource::Hotkey { target: HotkeyTarget::Hive(id.to_owned()), name: Some(id.to_owned()), hotkey: HotkeySetting::Off },
        state: LineState::Working,
    };
    model.shortcuts.lines.extend([hive("mail"), hive("work")]);
    let count = model.shortcuts.lines.len();
    assert_eq!(row_id_of(&model, count - 2), RowId::HiveHotkey(1));
    assert_eq!(row_id_of(&model, count - 1), RowId::HiveHotkey(0));
    assert_eq!(line_of(&model, RowId::HiveHotkey(0)).map(|(index, _)| index), Some(count - 1));
    let layout = keyboard(&model, Catalog::english());
    let names: Vec<String> = [RowId::HiveHotkey(0), RowId::HiveHotkey(1)]
        .into_iter()
        .map(|id| layout.row(id).expect("a hive's row").text.label.clone())
        .collect();
    assert_eq!(names, ["Work", "Mail"]);
}

/// Every label and state line of the list, in every shipped language, at the
/// default and the least width, with the real fonts.
#[test]
fn every_label_and_state_line_of_the_list_fits_in_every_language_at_both_widths() {
    let device = crate::render::RenderDevice::new().expect("a render device");
    let measure_context = device.text_core().measure_context();
    let measure = |text: &str, style| measure_context.measure_text(text, style).width;
    let model = model();
    let mut cut = Vec::new();
    for tag in crate::locale::offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for size in [SETTINGS_SIZE, SETTINGS_MINIMUM_SIZE] {
            let layout = lay_out_keyboard(&model, catalog, size, &measure);
            let hive = layout.row(RowId::HiveHotkey(0)).expect("the long-named hive's row");
            assert!(hive.text.label.len() > 30 && !hive.help_lines.is_empty(), "its help is measured too");
            for block in &layout.blocks {
                let Block::Row(row) = block else { continue };
                let own_help = row.help_lines.len() - row.lead_lines;
                if size == SETTINGS_SIZE && own_help > 1 && !row.text.locked() {
                    cut.push(format!("{tag} {:?} help takes {own_help} lines: {:?}", row.spec.id, row.help_lines));
                }
                for line in &row.help_lines {
                    if measure(line, TextStyle::Caption) > row.label_box.width() {
                        cut.push(format!("{tag} {} {:?} help line {line:?}", size.width, row.spec.id));
                    }
                }
                let width = measure(&row.text.label, TextStyle::Body).ceil();
                if width > row.label_box.width() {
                    cut.push(format!("{tag} {} {:?} {:?}", size.width, row.spec.id, row.text.label));
                }
                let Some(status) = &row.text.status else { continue };
                let widest = status.lines.iter().map(|line| measure(line, TextStyle::Caption)).fold(0.0, f32::max);
                if widest > row.label_box.width() {
                    cut.push(format!("{tag} {} {:?} state line {widest}", size.width, row.spec.id));
                }
            }
        }
    }
    assert!(cut.is_empty(), "cut:\n{}", cut.join("\n"));
}
