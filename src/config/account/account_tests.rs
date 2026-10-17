//! `[account]` at its seams: reading it from both files, the resolution that
//! fails closed, reports that never echo a value, and the guarantees that keep
//! it on this PC (exports never carry it, imports never touch it, Reset all
//! keeps it, presets never hold it).

use super::{AccountPicture, EffectiveAccount, Shown};
use crate::config::bundle::STAYS_LOCAL;
use crate::config::decode::decode;
use crate::config::diagnostic::{Diagnostic, FilePolicy, report_lines};
use crate::config::ini::parse;
use crate::config::look::{LookLayer, SettingKey};
use crate::config::mapping::map_document;
use crate::config::settings::SettingsStore;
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
