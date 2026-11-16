//! The info sheets: every sheet a row or a group opens has its words in every
//! catalog and no sheet text is left over; a sheet's words find the rows that
//! open it; and in the window, the button opens its sheet under its row or
//! atop its group's card, keeps the focus, holds no stops, and Esc closes the
//! innermost thing first.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SheetOwner;
use crate::config::BarStyle;
use crate::locale::{Catalog, TextKey};
use crate::render::theme::Palette;
use crate::render::{LayerPainter, RenderDevice};
use crate::ui::settings::copy::{self, GROUP_SHEETS, KeyPart, Sheet, SheetLine};
use crate::ui::settings::layout::Block;
use crate::ui::settings::pages::Page;
use crate::ui::settings::rows::{RowId, page_rows};
use crate::ui::settings::search::{search_rows, searched};
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model_on_screens;
use crate::ui::settings::{SettingsPainter, SettingsView};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

/// Every sheet a row or a group opens, once each.
fn every_sheet() -> Vec<&'static Sheet> {
    let sheets = Page::ALL
        .into_iter()
        .flat_map(page_rows)
        .filter_map(|spec| spec.detail)
        .chain(GROUP_SHEETS.iter().map(|(_, sheet)| *sheet));
    let mut unique: Vec<&'static Sheet> = Vec::new();
    for sheet in sheets {
        if !unique.iter().any(|kept| std::ptr::eq(*kept, sheet)) {
            unique.push(sheet);
        }
    }
    unique
}

/// Every key a sheet reads.
fn keys_of(sheet: &Sheet) -> Vec<TextKey> {
    let mut keys = vec![sheet.title];
    for line in sheet.lines {
        match line {
            SheetLine::Keys(parts, meaning) => {
                keys.extend(parts.iter().filter_map(|part| match part {
                    KeyPart::Name(key) => Some(*key),
                    KeyPart::Cap(_) => None,
                }));
                keys.push(*meaning);
            }
            SheetLine::Text(text) => keys.push(*text),
        }
    }
    keys
}

#[test]
fn every_sheet_s_words_are_in_every_catalog_and_none_is_left_over() {
    let sheets = every_sheet();
    assert_eq!(sheets.len(), 7, "the seven sheets");
    let reached: Vec<&str> = sheets.iter().flat_map(|sheet| keys_of(sheet)).map(TextKey::key).collect();
    for tag in crate::locale::offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let texts = catalog.every_text();
        for key in &reached {
            assert!(texts.iter().any(|(held, text)| held == key && !text.trim().is_empty()), "{tag} lacks {key}");
        }
        for (key, _) in texts.iter().filter(|(key, _)| key.starts_with("settings.sheet.")) {
            assert!(reached.contains(key), "{tag} {key} is no sheet's");
        }
    }
}

#[test]
fn a_sheet_s_words_find_the_rows_that_open_it_in_every_language() {
    for tag in crate::locale::offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for page in Page::ALL.into_iter().filter(|page| *page != Page::GetStarted) {
            for spec in page_rows(page).iter().filter(|spec| searched(spec.id)) {
                let sheets = [spec.detail, copy::group_sheet(spec.group)];
                for sheet in sheets.into_iter().flatten() {
                    for key in keys_of(sheet) {
                        let words = catalog.text(key);
                        let found = search_rows(words, catalog).iter().any(|hit| hit.spec.id == spec.id);
                        let elsewhere = crate::ui::settings::rows::home_of(spec.id).is_some_and(|home| home != page);
                        assert!(found || elsewhere, "{tag} {words:?} does not find {:?}", spec.id);
                    }
                }
            }
        }
        let found = |query: &str, row: RowId| search_rows(query, catalog).iter().any(|hit| hit.spec.id == row);
        assert!(found("win+t", RowId::WinKeyShortcuts), "{tag}: a chord finds its switch");
        let escape = format!("{}+{}", catalog.text(copy::KEY_CTRL), catalog.text(crate::ui::copy::KEY_ESCAPE));
        assert!(found(&escape, RowId::WinKeyStart), "{tag}: the group's sheet joins each of its rows");
    }
}

fn view() -> SettingsView {
    SettingsView::new(model_on_screens(&Default::default(), 1), BarStyle::Premium, Catalog::english())
}

fn draw(device: &RenderDevice, view: &mut SettingsView) {
    let palette = Palette::CORRIDOR;
    device
        .draw_pixels(960, 96, |context| SettingsPainter { view, palette: &palette }.paint_base(context))
        .expect("drawn");
}

fn key(view: &mut SettingsView, device: &RenderDevice, key: StartKey) {
    let event = StartKeyEvent::Pressed { key, modifiers: StartModifiers::default(), repeat: false };
    view.on_key(event, Instant::now());
    draw(device, view);
}

/// Where the open sheet sits among the content's blocks, and the block
/// before it.
fn sheet_after(view: &SettingsView) -> Option<&Block> {
    let at = view.layout.blocks.iter().position(|block| matches!(block, Block::Sheet(_)))?;
    view.layout.blocks.get(at.checked_sub(1)?)
}

#[test]
fn the_button_opens_its_sheet_under_its_row_keeps_the_focus_and_esc_closes_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    view.go_to(Page::QuickSettings);
    draw(&device, &mut view);
    let info = Target::Info(SheetOwner::Row(RowId::BluetoothGuard));
    assert!(view.hits.iter().any(|(_, target)| *target == info), "the row shows its button");
    view.focus = Some(info);
    key(&mut view, &device, StartKey::Enter);
    assert_eq!(view.focus, Some(info), "the focus stays on the button");
    let under = sheet_after(&view);
    assert!(matches!(under, Some(Block::Row(row)) if row.spec.id == RowId::BluetoothGuard), "{under:?}");
    let guard = view.layout.row(RowId::BluetoothGuard).expect("the row").bounds;
    let sheet = view.layout.blocks.iter().find_map(|block| match block {
        Block::Sheet(sheet) => Some(sheet.bounds),
        _ => None,
    });
    assert!(sheet.is_some_and(|sheet| sheet.top == guard.bottom && sheet.left == guard.left + 16.0), "{sheet:?}");
    key(&mut view, &device, StartKey::Tab);
    assert_eq!(view.focus, Some(Target::Toggle(RowId::BluetoothGuard)), "the sheet holds no stops");
    view.focus = Some(info);
    key(&mut view, &device, StartKey::Escape);
    assert_eq!(view.focus, Some(info), "Esc leaves the focus on the button");
    assert!(sheet_after(&view).is_none(), "and closes the sheet");
}

#[test]
fn a_group_s_sheet_opens_atop_its_card_on_both_its_pages() {
    let device = RenderDevice::new().expect("a render device");
    for page in [Page::Keyboard, Page::Taskbar] {
        let mut view = view();
        view.go_to(page);
        draw(&device, &mut view);
        let owner = SheetOwner::Group(copy::WIN_KEY_START.group);
        view.activate(Target::Info(owner), Instant::now());
        draw(&device, &mut view);
        assert!(matches!(sheet_after(&view), Some(Block::Card { .. })), "{page:?}: the sheet opens the card");
        view.activate(Target::Info(owner), Instant::now());
        draw(&device, &mut view);
        assert!(sheet_after(&view).is_none(), "{page:?}: the button closes it again");
    }
}

#[test]
fn esc_closes_a_confirm_before_the_sheet_and_a_page_change_closes_the_sheet() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    view.go_to(Page::QuickSettings);
    draw(&device, &mut view);
    let owner = SheetOwner::Row(RowId::BluetoothGuard);
    view.activate(Target::Info(owner), Instant::now());
    view.activate(Target::Button(RowId::ResetPage(Page::QuickSettings)), Instant::now());
    draw(&device, &mut view);
    assert_eq!(view.focus, Some(Target::ConfirmNo(RowId::ResetPage(Page::QuickSettings))));
    assert!(view.focus_visible, "the ring shows where Enter goes");
    key(&mut view, &device, StartKey::Escape);
    assert!(view.confirm.is_none() && view.sheet == Some(owner), "the confirm first");
    key(&mut view, &device, StartKey::Escape);
    assert_eq!(view.sheet, None, "then the sheet");
    view.activate(Target::Info(owner), Instant::now());
    view.go_to(Page::Bar);
    assert_eq!(view.sheet, None, "a page change closes it");
}

#[test]
fn a_search_closes_the_sheet_so_one_esc_clears_the_search() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    view.go_to(Page::QuickSettings);
    draw(&device, &mut view);
    view.activate(Target::Info(SheetOwner::Row(RowId::BluetoothGuard)), Instant::now());
    draw(&device, &mut view);
    key(&mut view, &device, StartKey::Find);
    view.on_key(StartKeyEvent::Character('b'), Instant::now());
    draw(&device, &mut view);
    key(&mut view, &device, StartKey::Down);
    assert_eq!(view.focus, Some(Target::Result(0)));
    key(&mut view, &device, StartKey::Escape);
    assert!(view.search.text().is_empty(), "one Esc clears the search");
    assert_eq!(view.focus, Some(Target::Search));
    assert!(view.focus_visible && view.sheet.is_none());
}

#[test]
fn back_returns_to_where_the_page_was_without_its_sheet() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = view();
    view.set_size(crate::ui::settings::SETTINGS_MINIMUM_SIZE);
    view.go_to(Page::QuickSettings);
    draw(&device, &mut view);
    view.activate(Target::Info(SheetOwner::Row(RowId::BluetoothGuard)), Instant::now());
    draw(&device, &mut view);
    let sheet = view.layout.blocks.iter().find_map(|block| match block {
        Block::Sheet(sheet) => Some(sheet.bounds),
        _ => None,
    });
    let sheet = sheet.expect("the sheet is laid out");
    let span = sheet.height() + super::SHEET_GAP;
    view.scroll = sheet.bottom + 20.0;
    assert!(view.scroll <= view.scroll_limit() - span, "a scroll the page holds without the sheet");
    let left_at = view.scroll;
    view.activate(Target::Nav(Page::Bar), Instant::now());
    draw(&device, &mut view);
    view.go_back();
    draw(&device, &mut view);
    assert_eq!(view.page, Page::QuickSettings);
    assert_eq!(view.scroll, left_at - span, "the same rows in view, the sheet closed");
}

#[test]
fn every_cap_is_a_mark_never_a_word_a_key_name_should_be() {
    for sheet in every_sheet() {
        for line in sheet.lines {
            if let SheetLine::Keys(parts, _) = line {
                for part in *parts {
                    if let KeyPart::Cap(cap) = part {
                        let letters = cap.chars().filter(|character| character.is_ascii_alphabetic()).count();
                        let marks = cap.chars().all(|character| character.is_ascii_alphanumeric() || character == '-');
                        assert!(marks && letters <= 1, "{cap:?} reads as a word: use a [key] name");
                    }
                }
            }
        }
    }
}

#[test]
fn a_chord_s_meaning_wraps_in_its_own_column_and_a_statement_across_the_panel() {
    let measure = |text: &str, _| text.chars().count() as f32 * 12.0;
    let caption = |text: &str| text.chars().count() as f32 * 12.0;
    for sheet in every_sheet() {
        let laid = super::lay_out_sheet((SheetOwner::Group(sheet.title), sheet), (0.0, 408.0, 0.0), &measure, Catalog::english());
        let inner = laid.bounds.width() - super::SHEET_PADDING * 2.0;
        for row in &laid.rows {
            let room = if row.caps.is_empty() { inner } else { inner - laid.keys_width };
            for line in &row.lines {
                assert!(caption(line) <= room, "{line:?} is wider than its column {room}");
            }
        }
    }
}
