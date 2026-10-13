//! `[shell]` in `state.ini`: whether the person kept Hexway as the taskbar on
//! this PC (`replace = kept`), bound to this Windows installation by a hash of
//! its `MachineGuid` (`installation`), and the Windows build it was kept on
//! (`kept_on_build`), so a feature update asks again. A section whose
//! `installation` does not match this installation counts as absent: a
//! profile copied to another PC never brings the takeover with it. Written
//! only when the person keeps the takeover or turns it off.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::super::ini::IniDocument;
use super::super::settings::StoreOperation;
use super::super::trust::sha256_hex;

const SECTION_SHELL: &str = "shell";
const KEY_REPLACE: &str = "replace";
const KEY_INSTALLATION: &str = "installation";
const KEY_KEPT_ON_BUILD: &str = "kept_on_build";
const KEY_WIN_KEY: &str = "win_key";
const KEY_SHORTCUTS: &str = "shortcuts";
const KEPT: &str = "kept";
/// What the hash covers before the `MachineGuid`, so the hash names this use.
const INSTALLATION_SALT: &str = "hexway-shell:";

/// Who the Windows key belongs to while Hexway holds the taskbar's place
/// (WK-1, WK-4): Windows by default, Hexway only by the person's choice on
/// this PC.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WinKeyOwner {
    #[default]
    Windows,
    Hexway,
}

impl WinKeyOwner {
    fn parse(text: &str) -> Option<WinKeyOwner> {
        if text.eq_ignore_ascii_case("hexway") {
            Some(WinKeyOwner::Hexway)
        } else if text.eq_ignore_ascii_case("windows") {
            Some(WinKeyOwner::Windows)
        } else {
            None
        }
    }

    fn token(self) -> &'static str {
        match self {
            WinKeyOwner::Windows => "windows",
            WinKeyOwner::Hexway => "hexway",
        }
    }
}

/// The two Windows key switches, as the flow offers them and the Keyboard
/// page writes them: the Windows key alone, and the Win chords.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShellWinKeys {
    pub win_key: WinKeyOwner,
    pub shortcuts: WinKeyOwner,
}

/// What `[shell]` holds, as written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellChoice {
    /// `replace = kept`.
    pub kept: bool,
    /// The installation the section belongs to: 16 lower-case hex digits.
    pub installation: Option<String>,
    pub kept_on_build: Option<u32>,
    /// The Windows key switches, as written; they apply only on the section's
    /// own installation.
    pub win_keys: ShellWinKeys,
}

impl ShellChoice {
    pub(super) fn from_document(document: &IniDocument) -> ShellChoice {
        let Some(section) = document.section(SECTION_SHELL) else {
            return ShellChoice::default();
        };
        let value = |key: &str| section.entry(key).map(|entry| entry.value.trim().to_owned());
        let owner = |key: &str| value(key).and_then(|text| WinKeyOwner::parse(&text)).unwrap_or_default();
        ShellChoice {
            kept: value(KEY_REPLACE).is_some_and(|text| text.eq_ignore_ascii_case(KEPT)),
            installation: value(KEY_INSTALLATION).filter(|text| is_installation(text)).map(|text| text.to_ascii_lowercase()),
            kept_on_build: value(KEY_KEPT_ON_BUILD).and_then(|text| text.parse().ok()),
            win_keys: ShellWinKeys {
                win_key: owner(KEY_WIN_KEY),
                shortcuts: owner(KEY_SHORTCUTS),
            },
        }
    }

    /// Whether the takeover was kept on the installation `installation`. An
    /// installation that cannot be told keeps nothing.
    pub fn kept_here(&self, installation: Option<&str>) -> bool {
        self.kept && installation.is_some() && self.installation.as_deref() == installation
    }

    /// The Windows key switches on the installation `installation`: a section
    /// that belongs to another PC (or none) keeps the keys Windows'.
    pub fn win_keys_here(&self, installation: Option<&str>) -> ShellWinKeys {
        if installation.is_some() && self.installation.as_deref() == installation {
            self.win_keys
        } else {
            ShellWinKeys::default()
        }
    }
}

/// Whether `text` reads as an installation: 16 hex digits.
fn is_installation(text: &str) -> bool {
    text.len() == 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The installation `machine_guid` names: the first 16 hex digits of the
/// SHA-256 of the salt and the `MachineGuid`, so the file never holds the
/// `MachineGuid` itself.
pub fn installation_of(machine_guid: &str) -> String {
    let mut digest = sha256_hex(format!("{INSTALLATION_SALT}{}", machine_guid.trim()).as_bytes());
    digest.truncate(16);
    digest
}

/// Write the takeover as kept on `installation`, on the Windows build
/// `build` when it reads, with the keyboard choices `keys` the flow took,
/// into the `state.ini` at `path`.
pub fn save_shell_kept(
    path: &Path,
    installation: &str,
    build: Option<u32>,
    keys: &ShellWinKeys,
) -> Result<(), String> {
    let set = |key: &str, value: String| StoreOperation::SetKey { section: SECTION_SHELL.to_owned(), key: key.to_owned(), value };
    let mut operations = vec![
        set(KEY_REPLACE, KEPT.to_owned()),
        set(KEY_INSTALLATION, installation.to_owned()),
        set(KEY_WIN_KEY, keys.win_key.token().to_owned()),
        set(KEY_SHORTCUTS, keys.shortcuts.token().to_owned()),
    ];
    operations.push(match build {
        Some(build) => set(KEY_KEPT_ON_BUILD, build.to_string()),
        None => StoreOperation::RemoveKey { section: SECTION_SHELL.to_owned(), key: KEY_KEPT_ON_BUILD.to_owned() },
    });
    super::save_state_operations(path, &operations)
}

/// Write the Windows key switches on `installation` into the `state.ini` at
/// `path`: the Keyboard page's act, binding the section to this PC when it
/// makes it.
pub fn save_shell_win_keys(path: &Path, installation: &str, keys: &ShellWinKeys) -> Result<(), String> {
    let set = |key: &str, value: String| StoreOperation::SetKey { section: SECTION_SHELL.to_owned(), key: key.to_owned(), value };
    super::save_state_operations(path, &[
        set(KEY_WIN_KEY, keys.win_key.token().to_owned()),
        set(KEY_SHORTCUTS, keys.shortcuts.token().to_owned()),
        set(KEY_INSTALLATION, installation.to_owned()),
    ])
}

/// Take the kept takeover out of the `state.ini` at `path`.
pub fn save_shell_off(path: &Path) -> Result<(), String> {
    let operation = StoreOperation::RemoveKey { section: SECTION_SHELL.to_owned(), key: KEY_REPLACE.to_owned() };
    super::save_state_operations(path, &[operation])
}

/// Take the Windows key switches out of the `state.ini` at `path`: Reset all
/// leaves them Windows' with the taskbar itself.
pub fn save_shell_keys_off(path: &Path) -> Result<(), String> {
    let remove = |key: &str| StoreOperation::RemoveKey { section: SECTION_SHELL.to_owned(), key: key.to_owned() };
    super::save_state_operations(path, &[remove(KEY_WIN_KEY), remove(KEY_SHORTCUTS)])
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        ShellChoice, ShellWinKeys, WinKeyOwner, installation_of, save_shell_kept, save_shell_keys_off,
        save_shell_off, save_shell_win_keys,
    };
    use crate::config::load_state;
    use crate::config::scratch::ScratchDirectory;

    #[test]
    fn the_installation_is_a_salted_hash_never_the_machine_guid() {
        let guid = "6f1c2a9e-0b7d-4d3e-9a51-2c8e7f40b1d6";
        let installation = installation_of(guid);
        assert_eq!(installation.len(), 16);
        assert!(installation.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert!(!guid.contains(&installation) && !installation.contains("6f1c2a9e"));
        assert_eq!(installation_of(&format!(" {guid} ")), installation, "the stored value's padding is ignored");
        assert_ne!(installation_of("6f1c2a9e-0b7d-4d3e-9a51-2c8e7f40b1d7"), installation);
    }

    #[test]
    fn a_kept_takeover_counts_only_on_the_installation_it_was_kept_on() {
        let folder = ScratchDirectory::new("state_shell");
        let path = folder.write("state.ini", b"; mine\r\n[quiet]\r\nuntil = off_by_hand\r\n");
        let here = installation_of("here");
        save_shell_kept(&path, &here, Some(26200), &ShellWinKeys::default()).expect("saved");
        let state = load_state(Some(&path));
        assert_eq!(state.shell, ShellChoice { kept: true, installation: Some(here.clone()), kept_on_build: Some(26200), win_keys: ShellWinKeys::default() });
        assert!(state.shell.kept_here(Some(&here)));
        assert!(!state.shell.kept_here(Some(&installation_of("a copied profile"))));
        assert!(!state.shell.kept_here(None), "an installation that cannot be told keeps nothing");
        assert!(state.quiet.until.is_some(), "the other sections stay");
        save_shell_off(&path).expect("saved");
        let off = load_state(Some(&path)).shell;
        assert!(!off.kept && !off.kept_here(Some(&here)));
    }

    #[test]
    fn a_section_that_does_not_read_keeps_nothing() {
        let state = crate::config::state_file::StateFile::from_bytes(
            b"[shell]\nreplace = yes\ninstallation = 5d1f0c8a93b7e214\nkept_on_build = soon\n",
        );
        assert!(!state.shell.kept, "only kept counts");
        assert_eq!(state.shell.kept_on_build, None);
        let short = crate::config::state_file::StateFile::from_bytes(b"[shell]\nreplace = kept\ninstallation = 5d1f\n");
        assert!(!short.shell.kept_here(Some("5d1f")), "an installation must be 16 hex digits");
    }

    #[test]
    fn keep_writes_the_flows_keyboard_choices_with_the_choice() {
        let folder = ScratchDirectory::new("state_shell_win_keys");
        let path = folder.write("state.ini", b"[shell]\nreplace = kept\ninstallation = 5d1f0c8a93b7e214\n");
        let here = installation_of("here");
        let keys = ShellWinKeys { win_key: WinKeyOwner::Hexway, shortcuts: WinKeyOwner::Hexway };
        save_shell_kept(&path, &here, Some(26200), &keys).expect("saved");
        let state = load_state(Some(&path)).shell;
        assert_eq!(state.win_keys, keys);
        assert_eq!(state.win_keys_here(Some(&here)), keys);
        assert_eq!(
            state.win_keys_here(Some(&installation_of("another pc"))),
            ShellWinKeys::default(),
            "a copied section keeps the keys Windows'"
        );
        assert_eq!(state.win_keys_here(None), ShellWinKeys::default());
    }

    #[test]
    fn the_keyboard_page_writes_the_keys_on_its_own_installation_and_reset_all_takes_them_out() {
        let folder = ScratchDirectory::new("state_shell_win_keys_page");
        let path = folder.write("state.ini", b"[quiet]\r\nuntil = off_by_hand\r\n");
        let here = installation_of("here");
        let keys = ShellWinKeys { win_key: WinKeyOwner::Hexway, shortcuts: WinKeyOwner::Windows };
        save_shell_win_keys(&path, &here, &keys).expect("saved");
        let state = load_state(Some(&path)).shell;
        assert_eq!(state.win_keys, keys, "the section is made and bound");
        assert_eq!(state.win_keys_here(Some(&here)), keys);
        assert!(!state.kept, "writing the keys never keeps the takeover");
        assert!(load_state(Some(&path)).quiet.until.is_some(), "the other sections stay");
        save_shell_keys_off(&path).expect("saved");
        let reset = load_state(Some(&path)).shell;
        assert_eq!(reset.win_keys, ShellWinKeys::default());
        assert_eq!(reset.win_keys_here(Some(&here)), ShellWinKeys::default());
    }

    #[test]
    fn the_win_keys_read_only_hexway_and_windows() {
        let state = crate::config::state_file::StateFile::from_bytes(
            b"[shell]\ninstallation = 5d1f0c8a93b7e214\nwin_key = HEXWAY\nshortcuts = sometimes\n",
        );
        assert_eq!(state.shell.win_keys.win_key, WinKeyOwner::Hexway);
        assert_eq!(state.shell.win_keys.shortcuts, WinKeyOwner::Windows, "anything but hexway is Windows'");
        assert_eq!(
            state.shell.win_keys_here(Some("5d1f0c8a93b7e214")).win_key,
            WinKeyOwner::Hexway
        );
    }
}
