//! `[account]` at its seams: reading it from both files, the resolution that
//! fails closed, reports that never echo a value, and the guarantees that keep
//! it on this PC (exports never carry it, imports never touch it, Reset all
//! keeps it, presets never hold it).

use super::{AccountLayout, AccountPicture, EffectiveAccount, NotchSize, Shown, drawn_layout};
use crate::config::bundle::STAYS_LOCAL;
use crate::config::decode::decode;
use crate::config::diagnostic::{Diagnostic, FilePolicy, report_lines};
use crate::config::docking::DockEdge;
use crate::config::ini::parse;
use crate::config::look::{LookLayer, SettingKey};
use crate::config::mapping::map_document;
use crate::config::settings::{Edit, SettingsStore, StoreOperation};
use crate::config::start::TileIcon;

/// What `settings.ini` holding `text` says, and its reports.
fn settings(text: &str) -> (LookLayer, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();
    let store = SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("decodes");
    (store.look().clone(), diagnostics)
}

/// What `config.ini` holding `text` says, and its reports.
fn config(text: &str) -> (LookLayer, Vec<Diagnostic>) {
    let mut diagnostics = Vec::new();
    let document = parse(&decode(text.as_bytes()).expect("decodes"), &mut diagnostics);
    let file = map_document(&document, &mut diagnostics);
    (file.look, diagnostics)
}

fn account(config_text: &str, settings_text: &str) -> EffectiveAccount {
    EffectiveAccount::layered(&config(config_text).0.account, &settings(settings_text).0.account)
}

#[test]
fn both_files_read_the_section_ignoring_case() {
    let read = account("", "[ACCOUNT]\nAlias =   Night   shift \npicture = glyph:bolt\npicture_zoom = 1.5\n");
    assert_eq!(read.name, Shown::Own("Night shift".to_owned()));
    assert_eq!(
        read.picture,
        Shown::Own(AccountPicture {
            icon: TileIcon::Glyph("bolt".to_owned()),
            focus: (50, 50),
            zoom: 150,
        })
    );
    let locked = account("[account]\nalias = Corridor\n", "[account]\nalias = Mine\n");
    assert_eq!(locked.name, Shown::Own("Corridor".to_owned()));
    assert!(config("[account]\nalias = Corridor\n").0.sets(SettingKey::AccountAlias));
}

#[test]
fn silence_shows_windows_and_anything_unusable_withholds() {
    assert_eq!(account("", ""), EffectiveAccount::default());
    assert_eq!(account("", "[account]\nalias =    \n").name, Shown::Windows);
    let unusable = account("", "[account]\nalias = \u{202E}\u{7}\npicture = image:../x.png\n");
    assert_eq!((unusable.name, unusable.picture), (Shown::Withheld, Shown::Withheld));
    let control = account("", "[account]\npicture = letters:a\u{7}\n");
    assert_eq!(control.picture, Shown::Withheld);
    let under = account("[account]\nalias = \u{7}\n", "[account]\nalias = Mine\n");
    assert_eq!(under.name, Shown::Own("Mine".to_owned()), "the first usable value shows");
    let crop_only = account("", "[account]\npicture_focus = 9, 9\npicture_zoom = 80\n");
    assert_eq!(crop_only.picture, Shown::Windows, "a bad crop falls back on its own");
}

#[test]
fn a_section_set_aside_or_a_file_that_failed_to_load_withholds() {
    let broken = "[account]\nalias = Night\nnot a line\n";
    assert_eq!(account("", broken).name, Shown::Withheld);
    assert_eq!(account(broken, "").picture, Shown::Withheld);
    let failed = SettingsStore::empty(crate::config::StoreSource::FailedToLoad);
    let read = EffectiveAccount::layered(&LookLayer::default().account, &failed.look().account);
    assert_eq!((read.name, read.picture), (Shown::Withheld, Shown::Withheld));
    let absent = SettingsStore::empty(crate::config::StoreSource::Absent);
    let first_run = EffectiveAccount::layered(&LookLayer::default().account, &absent.look().account);
    assert_eq!(first_run, EffectiveAccount::default());
}

#[test]
fn no_report_ever_echoes_an_account_value() {
    let sentinel = "SENTINEL";
    let text = format!(
        "[account]\nalias = \u{7}{sentinel}\u{202E}\u{7}\npicture = image:{sentinel}\n\
         picture_focus = {sentinel}\npicture_zoom = {sentinel}\n{sentinel}_key = x\n"
    );
    let text = text.replace("\u{7}SENTINEL\u{202E}\u{7}", "\u{7}\u{202E}");
    let (_, settings_reports) = settings(&text);
    let (_, config_reports) = config(&text);
    assert!(settings_reports.len() >= 4, "{settings_reports:?}");
    for (file, policy, reports) in [
        ("settings.ini", FilePolicy::SettingsFile, settings_reports),
        ("config.ini", FilePolicy::ConfigFile, config_reports),
    ] {
        for line in report_lines(file, policy, reports) {
            let shown = line.replace("SENTINEL_key", "");
            assert!(!shown.contains(sentinel), "{line}");
        }
    }
}

#[test]
fn the_account_stays_on_this_pc_and_reset_all_keeps_it() {
    for key in [
        SettingKey::AccountAlias,
        SettingKey::AccountPicture,
        SettingKey::AccountPictureFocus,
        SettingKey::AccountPictureZoom,
    ] {
        assert!(STAYS_LOCAL.contains(&key), "{key:?}");
        assert!(key.kept_by_reset_all(), "{key:?}");
    }
    assert!(!SettingKey::Accent.kept_by_reset_all());
}

#[test]
fn the_layout_is_compact_when_absent_and_reads_each_value() {
    assert_eq!(account("", "").layout, AccountLayout::Compact);
    for (token, layout) in [
        ("compact", AccountLayout::Compact),
        ("row", AccountLayout::Row),
        ("stacked", AccountLayout::Stacked),
        ("two_lines", AccountLayout::TwoLines),
        ("notch", AccountLayout::Notch),
        ("search", AccountLayout::InSearch),
        ("footer", AccountLayout::Footer),
    ] {
        assert_eq!(layout.token(), token);
        assert_eq!(account("", &format!("[account]\nlayout = {token}\n")).layout, layout);
        assert_eq!(account("", &format!("[ACCOUNT]\nLayout =  {}  \n", token.to_uppercase())).layout, layout);
    }
}

#[test]
fn an_unknown_layout_is_compact_and_reported_without_its_value() {
    let (look, reports) = settings("[account]\nlayout = SENTINEL\n");
    assert_eq!(EffectiveAccount::layered(&LookLayer::default().account, &look.account).layout, AccountLayout::Compact);
    assert_eq!(reports.len(), 1, "{reports:?}");
    for line in report_lines("settings.ini", FilePolicy::SettingsFile, reports) {
        assert!(!line.contains("SENTINEL"), "{line}");
    }
    assert_eq!(account("[account]\nlayout = SENTINEL\n", "[account]\nlayout = row\n").layout, AccountLayout::Row);
    assert_eq!(account("", "[account]\nlayout =   \n").layout, AccountLayout::Compact);
}

#[test]
fn config_ini_sets_and_locks_the_layout() {
    assert!(!config("").0.sets(SettingKey::AccountLayout));
    assert!(config("[account]\nlayout = stacked\n").0.sets(SettingKey::AccountLayout));
    assert!(!config("[account]\nlayout = nonsense\n").0.sets(SettingKey::AccountLayout));
    assert_eq!(account("[account]\nlayout = stacked\n", "[account]\nlayout = footer\n").layout, AccountLayout::Stacked);
}

#[test]
fn the_layout_is_written_and_read_back_in_settings_ini() {
    for layout in AccountLayout::TOKENS.map(|(layout, _)| layout) {
        let StoreOperation::SetKey { section, key, value } = Edit::AccountLayout(layout).operation() else {
            panic!("a layout edit sets a key");
        };
        assert_eq!((section.as_str(), key.as_str()), ("account", "layout"));
        assert_eq!(account("", &format!("[{section}]\n{key} = {value}\n")).layout, layout);
    }
}

#[test]
fn the_layout_is_never_exported_and_reset_all_keeps_it() {
    assert!(STAYS_LOCAL.contains(&SettingKey::AccountLayout));
    assert!(SettingKey::AccountLayout.kept_by_reset_all());
    assert!(SettingKey::ALL.contains(&SettingKey::AccountLayout));
}

#[test]
fn the_notch_draws_stacked_on_a_top_bar_or_without_room_and_nothing_else_changes() {
    let edges = [None, Some(DockEdge::Top), Some(DockEdge::Bottom), Some(DockEdge::Left), Some(DockEdge::Right)];
    for chosen in AccountLayout::TOKENS.map(|(layout, _)| layout) {
        for edge in edges {
            for room in [true, false] {
                let notch_falls = chosen == AccountLayout::Notch && (edge == Some(DockEdge::Top) || !room);
                let expected = if notch_falls { AccountLayout::Stacked } else { chosen };
                assert_eq!(drawn_layout(chosen, edge, room), expected, "{chosen:?} {edge:?} {room}");
            }
        }
    }
    assert_eq!(drawn_layout(AccountLayout::Notch, None, true), AccountLayout::Notch);
    assert_eq!(drawn_layout(AccountLayout::Notch, Some(DockEdge::Bottom), true), AccountLayout::Notch);
}

#[test]
fn the_notch_size_is_medium_when_absent_and_reads_each_value() {
    assert_eq!(account("", "").notch_size, NotchSize::Medium);
    assert_eq!(EffectiveAccount::default().notch_size, NotchSize::Medium);
    for (token, size) in [("small", NotchSize::Small), ("medium", NotchSize::Medium), ("large", NotchSize::Large)] {
        assert_eq!(size.token(), token);
        assert_eq!(account("", &format!("[account]\nnotch_size = {token}\n")).notch_size, size);
        assert_eq!(account("", &format!("[ACCOUNT]\nNotch_Size =  {}  \n", token.to_uppercase())).notch_size, size);
    }
}

#[test]
fn an_unknown_notch_size_is_medium_and_reported_without_its_value() {
    let (look, reports) = settings("[account]\nnotch_size = SENTINEL\n");
    let read = EffectiveAccount::layered(&LookLayer::default().account, &look.account);
    assert_eq!(read.notch_size, NotchSize::Medium);
    assert_eq!(reports.len(), 1, "{reports:?}");
    for line in report_lines("settings.ini", FilePolicy::SettingsFile, reports) {
        assert!(!line.contains("SENTINEL"), "{line}");
        assert!(line.contains("notch_size"), "{line}");
    }
    let under = account("[account]\nnotch_size = SENTINEL\n", "[account]\nnotch_size = large\n");
    assert_eq!(under.notch_size, NotchSize::Large);
    assert_eq!(account("", "[account]\nnotch_size =   \n").notch_size, NotchSize::Medium);
}

#[test]
fn config_ini_sets_and_locks_the_notch_size() {
    assert!(!config("").0.sets(SettingKey::AccountNotchSize));
    assert!(config("[account]\nnotch_size = small\n").0.sets(SettingKey::AccountNotchSize));
    assert!(!config("[account]\nnotch_size = huge\n").0.sets(SettingKey::AccountNotchSize));
    let locked = account("[account]\nnotch_size = small\n", "[account]\nnotch_size = large\n");
    assert_eq!(locked.notch_size, NotchSize::Small);
}

#[test]
fn the_notch_size_is_written_and_read_back_never_exported_and_kept_by_reset_all() {
    for size in NotchSize::TOKENS.map(|(size, _)| size) {
        let StoreOperation::SetKey { section, key, value } = Edit::AccountNotchSize(size).operation() else {
            panic!("a notch size edit sets a key");
        };
        assert_eq!((section.as_str(), key.as_str()), ("account", "notch_size"));
        assert_eq!(account("", &format!("[{section}]\n{key} = {value}\n")).notch_size, size);
    }
    assert!(STAYS_LOCAL.contains(&SettingKey::AccountNotchSize));
    assert!(SettingKey::AccountNotchSize.kept_by_reset_all());
    assert!(SettingKey::ALL.contains(&SettingKey::AccountNotchSize));
}
