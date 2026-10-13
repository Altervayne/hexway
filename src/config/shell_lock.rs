//! `config.ini`'s `[shell]`: `replace = never` keeps Hexway from replacing
//! the Windows taskbar on this PC, for a shared PC or an administrator, and
//! the switch in Settings shows locked with that line. Nothing in a file can
//! turn the takeover on: any other value is reported and ignored. In
//! `settings.ini`, `[shell]` is an unknown section like any other.

// -- Crate Imports --
use super::diagnostic::Diagnostic;
use super::ini::IniSection;
use super::lock_lines::LockLine;
use super::values::{read_value, report_unknown_keys};

pub(super) const SECTION_SHELL: &str = "shell";
const KEY_REPLACE: &str = "replace";
const NEVER: &str = "never";

/// The line `[shell] replace = never` that locks the takeover off, when the
/// section has it.
pub(super) fn read_shell_section(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) -> Option<LockLine<()>> {
    report_unknown_keys(section, &[KEY_REPLACE], diagnostics);
    let parse = |text: &str| if text.trim().eq_ignore_ascii_case(NEVER) { Ok(()) } else { Err("never") };
    let ((), entry) = read_value(section, KEY_REPLACE, parse, "the switch in Settings", diagnostics)?;
    Some(LockLine {
        key: (),
        section: section.name.clone(),
        written_key: entry.key.clone(),
        value: entry.value.clone(),
        line_number: entry.line_number,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::ConfigFile;

    fn config(text: &str) -> ConfigFile {
        let path = std::env::temp_dir().join(format!("hexway-shell-lock-{}-{}.ini", std::process::id(), text.len()));
        std::fs::write(&path, text).expect("written");
        let (config, _) = crate::config::load(&path);
        let _ = std::fs::remove_file(&path);
        config
    }

    #[test]
    fn never_locks_the_takeover_off_with_its_line() {
        let locked = config("[Shell]\nReplace = Never\n").shell_lock.expect("locked");
        assert_eq!(locked.text(), "[Shell] Replace = Never");
        assert_eq!(locked.line_number, 2);
    }

    #[test]
    fn nothing_in_config_ini_turns_the_takeover_on() {
        for text in ["[shell]\nreplace = kept\n", "[shell]\nreplace = always\n", "[shell]\nreplace = yes\n", "[shell]\n", ""] {
            assert_eq!(config(text).shell_lock, None, "{text:?}");
        }
    }
}
