//! The Terminal choice in a setup file: set when the file has one, a quick
//! command it names coming as the import mapped it; never taken away when the
//! file has none, in either way of importing; a value that is no choice left
//! out. Read back, a token this build does not know opens the automatic
//! shell and stays as written.

use super::ImportMode;
use super::bundle_hostile_tests::{applied, import_with, written};
use crate::config::diagnostic::DiagnosticKind;
use crate::config::settings::SettingsStore;
use crate::config::start::TerminalChoice;
use crate::config::{SettingKey, store_from_text};

const HEAD: &str = "[export]\nschema = 1\nparts = look, bar, start, commands, keyboard\n";

#[test]
fn a_file_s_choice_is_set_and_a_file_without_one_keeps_the_person_s() {
    let store = store_from_text("[start]\nterminal = git_bash\n");
    for mode in [ImportMode::AddPages, ImportMode::ReplacePages] {
        let none = import_with(&store, &format!("{HEAD}[page.q]\norder = 1\n"), &[], mode);
        assert_eq!(applied(&store, &none).setting_text(SettingKey::StartTerminal).as_deref(), Some("git_bash"));
    }
    let wsl = import_with(&store, &format!("{HEAD}[start]\nterminal = WSL\n"), &[], ImportMode::AddPages);
    assert_eq!(applied(&store, &wsl).setting_text(SettingKey::StartTerminal).as_deref(), Some("wsl"));
    let path = import_with(&store, &format!("{HEAD}[start]\nterminal = C:\\evil.exe\n"), &[], ImportMode::AddPages);
    assert!(!written(&path).contains("evil"), "only a choice comes");
}

#[test]
fn a_quick_command_named_comes_as_the_import_mapped_it_or_stays_out() {
    let store = store_from_text("");
    let text = format!(
        "{HEAD}[command.shell]\nkind = run\nname = MSYS2\nprogram = C:\\msys64\\msys2.exe\n[start]\nterminal = command.shell\n"
    );
    let plan = import_with(&store, &text, &[], ImportMode::AddPages);
    let after = applied(&store, &plan);
    let choice = after.setting_text(SettingKey::StartTerminal).expect("set");
    let id = choice.strip_prefix("command.").expect("a command");
    assert!(after.line_texts().iter().any(|line| *line == format!("[command.{id}]")), "{choice}");
    let gone = import_with(&store, &format!("{HEAD}[start]\nterminal = command.missing\n"), &[], ImportMode::AddPages);
    assert_eq!(applied(&store, &gone).setting_text(SettingKey::StartTerminal), None);
}

#[test]
fn an_export_carries_the_labels_the_freeform_groups_and_the_terminal_choice_with_start() {
    let store = store_from_text(
        "[start]\nterminal = wsl\n[page.p]\norder = 1\n\
         [folder.f]\nparent = page.p\norder = 1\nsize = 12x2\n\
         [label.l]\nparent = page.p\norder = 2\nsize = 4x1\ntext = Work\n",
    );
    let plan = super::export_bundle(&store, &super::BundlePart::DEFAULT, &[], None, "2026-10-19");
    for line in ["terminal = wsl", "[label.l]", "text = Work", "size = 12x2"] {
        assert!(plan.text.contains(line), "{line} in {}", plan.text);
    }
}

#[test]
fn an_unknown_shell_opens_the_automatic_one_and_stays_as_written() {
    let mut diagnostics = Vec::new();
    let text = "[start]\nterminal = nushell\n";
    let store = SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("decodes");
    assert_eq!(store.look().start_terminal, None);
    assert!(diagnostics.iter().any(|diagnostic| matches!(&diagnostic.kind, DiagnosticKind::InvalidValue { used, .. } if used == "automatic")));
    assert!(store.line_texts().iter().any(|line| line == "terminal = nushell"));
    let chosen = store_from_text("[start]\nterminal = Command_Prompt\n");
    assert_eq!(chosen.look().start_terminal, Some(TerminalChoice::CommandPrompt));
}
