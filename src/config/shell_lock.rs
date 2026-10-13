//! `config.ini`'s `[shell]`: `replace = never` keeps Hexway from replacing
//! the Windows taskbar on this PC, for a shared PC or an administrator, and
//! `win_key = never` / `shortcuts = never` keep the Windows key switches off;
//! each switch in Settings shows locked with its line. Nothing in a file can
//! turn the takeover or the switches on: any other value is reported and
//! ignored. In `settings.ini`, `[shell]` is an unknown section like any other.

// -- Crate Imports --
use super::diagnostic::Diagnostic;
use super::ini::IniSection;
use super::lock_lines::LockLine;
use super::values::{read_value, report_unknown_keys};

pub(super) const SECTION_SHELL: &str = "shell";
const KEY_REPLACE: &str = "replace";
const KEY_WIN_KEY: &str = "win_key";
const KEY_SHORTCUTS: &str = "shortcuts";
const NEVER: &str = "never";

/// The `[shell]` lines that lock what the person can switch, each with its
/// own line for Settings to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellLocks {
    /// `replace = never`: the takeover stays off.
    pub replace: Option<LockLine<()>>,
    /// `win_key = never`: the Windows key alone stays Windows'.
    pub win_key: Option<LockLine<()>>,
    /// `shortcuts = never`: Win+1 to 9, Win+T and Win+B stay Windows'.
    pub shortcuts: Option<LockLine<()>>,
}

impl ShellLocks {
    /// Whether any of the three is locked.
    pub fn any(&self) -> bool {
        self.replace.is_some() || self.win_key.is_some() || self.shortcuts.is_some()
    }
}

/// Read `config.ini`'s `[shell]` section into the locks it holds.
pub(super) fn read_shell_section(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) -> ShellLocks {
    report_unknown_keys(section, &[KEY_REPLACE, KEY_WIN_KEY, KEY_SHORTCUTS], diagnostics);
    let parse = |text: &str| if text.trim().eq_ignore_ascii_case(NEVER) { Ok(()) } else { Err("never") };
    let mut lock = |key: &str| {
        read_value(section, key, parse, "the switch in Settings", diagnostics).map(|((), entry)| LockLine {
            key: (),
            section: section.name.clone(),
            written_key: entry.key.clone(),
            value: entry.value.clone(),
            line_number: entry.line_number,
        })
    };
    ShellLocks {
        replace: lock(KEY_REPLACE),
        win_key: lock(KEY_WIN_KEY),
        shortcuts: lock(KEY_SHORTCUTS),
    }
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
        let locked = config("[Shell]\nReplace = Never\n").shell_lock;
        let line = locked.replace.as_ref().expect("locked");
        assert_eq!(line.text(), "[Shell] Replace = Never");
        assert_eq!(line.line_number, 2);
        assert!(locked.any() && locked.win_key.is_none() && locked.shortcuts.is_none());
    }

    #[test]
    fn never_locks_each_windows_key_switch_with_its_own_line() {
        let locked = config("[shell]\nwin_key = never\nshortcuts = NEVER\n").shell_lock;
        assert!(locked.replace.is_none());
        assert_eq!(locked.win_key.as_ref().expect("locked").text(), "[shell] win_key = never");
        assert_eq!(locked.shortcuts.as_ref().expect("locked").text(), "[shell] shortcuts = NEVER");
        assert!(locked.any());
    }

    #[test]
    fn nothing_in_config_ini_turns_anything_on() {
        for text in [
            "[shell]\nreplace = kept\n",
            "[shell]\nreplace = always\n",
            "[shell]\nreplace = yes\n",
            "[shell]\nwin_key = hexway\n",
            "[shell]\nshortcuts = on\n",
            "[shell]\nwin_key = always\n",
            "[shell]\n",
            "",
        ] {
            let locks = config(text).shell_lock;
            assert!(locks.replace.is_none() && locks.win_key.is_none() && locks.shortcuts.is_none(), "{text:?}");
            assert!(!locks.any());
        }
    }
}
