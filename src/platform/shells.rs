//! The shells installed on this PC, found without starting anything: the
//! registry and file checks only. Windows Terminal by its command alias (an
//! app execution link, seen without following it); PowerShell 7 or later by
//! its install records, its folders, its alias or the `PATH`, the highest
//! stable version first; Windows PowerShell and Command Prompt by their
//! paths, Command Prompt with the policy that turns it off; Git Bash by Git
//! for Windows' install record, never a bare `bash.exe`, which is WSL's old
//! launcher; WSL's distributions by their records, never by asking `wsl.exe`,
//! which starts the service. Only local paths are looked at, so a sleeping
//! network drive never holds the worker. Also the policy that turns Control
//! Panel off.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::launch_environment::refresh_launch_environment;
use super::path_probe::is_network_path;
use super::registry_read::{Hive, dword, subkeys, text};

const POWERSHELL_VERSIONS: &str = "SOFTWARE\\Microsoft\\PowerShellCore\\InstalledVersions";
const GIT_FOR_WINDOWS: [&str; 2] = ["SOFTWARE\\GitForWindows", "SOFTWARE\\WOW6432Node\\GitForWindows"];
const WSL_DISTRIBUTIONS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Lxss";
const SYSTEM_POLICIES: &str = "Software\\Policies\\Microsoft\\Windows\\System";
const EXPLORER_POLICIES: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer";
/// Docker's own distributions, which are its machinery, not shells.
const NOT_SHELLS: [&str; 2] = ["docker-desktop", "docker-desktop-data"];
const SYSTEM_ROOT_VARIABLE: &str = "SystemRoot";
const WINDOWS_FOLDER: &str = "C:\\Windows";
const VERSION_VALUE: &str = "SemanticVersion";

/// Windows Terminal's app and its preview's, as the apps list names them:
/// what opens Windows Terminal when its command alias is off.
pub const WINDOWS_TERMINAL_APPS: [&str; 2] = [
    "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
    "Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe!App",
];

/// What this PC has.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DetectedShells {
    /// Windows Terminal's `wt.exe` alias, when it is on.
    pub terminal_alias: Option<String>,
    /// PowerShell 7 or later, by its program's full path.
    pub powershell: Option<String>,
    pub windows_powershell: Option<String>,
    pub command_prompt: Option<String>,
    /// A policy turns Command Prompt off.
    pub command_prompt_off: bool,
    /// Git Bash's `bin\bash.exe`.
    pub git_bash: Option<String>,
    /// The usable WSL distributions by name, the default one first.
    pub wsl: Vec<String>,
}

/// Find the shells this PC has, on the `PATH` Windows holds now.
pub fn detect_shells() -> DetectedShells {
    refresh_launch_environment();
    let system = std::env::var(SYSTEM_ROOT_VARIABLE).unwrap_or_else(|_| WINDOWS_FOLDER.to_owned());
    let local = std::env::var("LOCALAPPDATA").ok();
    let system32 = format!("{system}\\System32");
    let present = |path: String| is_file(&path).then_some(path);
    DetectedShells {
        terminal_alias: local
            .as_deref()
            .map(|local| format!("{local}\\Microsoft\\WindowsApps\\wt.exe"))
            .filter(|alias| is_alias(alias)),
        powershell: pick_powershell(powershell_candidates(local.as_deref())),
        windows_powershell: present(format!("{system32}\\WindowsPowerShell\\v1.0\\powershell.exe")),
        command_prompt: present(format!("{system32}\\cmd.exe")),
        command_prompt_off: [Hive::User, Hive::Machine]
            .into_iter()
            .any(|hive| matches!(dword(hive, SYSTEM_POLICIES, "DisableCMD"), Some(1 | 2))),
        git_bash: git_bash(),
        wsl: wsl_distributions(),
    }
}

/// Whether a policy turns Control Panel off, for the person or the machine.
pub fn control_panel_turned_off() -> bool {
    [Hive::User, Hive::Machine]
        .into_iter()
        .any(|hive| dword(hive, EXPLORER_POLICIES, "NoControlPanel").is_some_and(|value| value != 0))
}

fn is_local(path: &str) -> bool {
    Path::new(path).is_absolute() && !is_network_path(path)
}

fn is_file(path: &str) -> bool {
    is_local(path) && Path::new(path).is_file()
}

/// An app execution alias exists as a link that following would fail on.
fn is_alias(path: &str) -> bool {
    is_local(path) && std::fs::symlink_metadata(path).is_ok()
}

/// One place PowerShell 7 may be: its program, its version as numbers, and
/// whether it is a preview.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PowerShellCandidate {
    path: String,
    version: Vec<u32>,
    preview: bool,
}

/// The numbers of a version such as `7.4.6` or `7-preview`, and whether it
/// is a preview.
fn read_version(text: &str) -> (Vec<u32>, bool) {
    let (numbers, rest) = text.split_once('-').unwrap_or((text, ""));
    let version = numbers
        .split('.')
        .map_while(|part| part.trim().parse::<u32>().ok())
        .collect();
    (version, rest.to_ascii_lowercase().contains("preview"))
}

fn powershell_candidates(local: Option<&str>) -> Vec<PowerShellCandidate> {
    let mut found = Vec::new();
    for hive in [Hive::Machine, Hive::User] {
        for guid in subkeys(hive, POWERSHELL_VERSIONS) {
            let key = format!("{POWERSHELL_VERSIONS}\\{guid}");
            let Some(folder) = text(hive, &key, "InstallLocation") else {
                continue;
            };
            let (version, preview) = read_version(&text(hive, &key, VERSION_VALUE).unwrap_or_default());
            let path = format!("{}\\pwsh.exe", folder.trim_end_matches('\\'));
            found.push(PowerShellCandidate { path, version, preview });
        }
    }
    if let Ok(program_files) = std::env::var("ProgramFiles") {
        let root = format!("{program_files}\\PowerShell");
        for entry in std::fs::read_dir(&root).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let (version, preview) = read_version(&name);
            let path = format!("{root}\\{name}\\pwsh.exe");
            found.push(PowerShellCandidate { path, version, preview });
        }
    }
    let alias = local.map(|local| format!("{local}\\Microsoft\\WindowsApps\\pwsh.exe"));
    let on_path = std::env::var("PATH").ok().and_then(|path| {
        path.split(';')
            .map(|folder| format!("{}\\pwsh.exe", folder.trim().trim_end_matches('\\')))
            .find(|program| is_file(program))
    });
    found.retain(|candidate| is_file(&candidate.path));
    // An alias or a program on the PATH says no version: it comes last.
    for path in [alias.filter(|alias| is_alias(alias)), on_path].into_iter().flatten() {
        found.push(PowerShellCandidate {
            path,
            version: Vec::new(),
            preview: false,
        });
    }
    found
}

/// The highest stable version, or the highest preview when nothing stable
/// is installed; of equals, the first found.
fn pick_powershell(candidates: Vec<PowerShellCandidate>) -> Option<String> {
    let mut best: Option<PowerShellCandidate> = None;
    for candidate in candidates {
        let better = best.as_ref().is_none_or(|held| {
            (!candidate.preview, &candidate.version) > (!held.preview, &held.version)
        });
        if better {
            best = Some(candidate);
        }
    }
    best.map(|candidate| candidate.path)
}

/// Git for Windows' `bin\bash.exe`, from its install record.
fn git_bash() -> Option<String> {
    let records = [Hive::Machine, Hive::User]
        .into_iter()
        .map(|hive| (hive, GIT_FOR_WINDOWS[0]))
        .chain(std::iter::once((Hive::Machine, GIT_FOR_WINDOWS[1])));
    records
        .filter_map(|(hive, key)| text(hive, key, "InstallPath"))
        .map(|folder| format!("{}\\bin\\bash.exe", folder.trim_end_matches('\\')))
        .find(|program| is_file(program))
}

/// The installed WSL distributions, the default one first.
fn wsl_distributions() -> Vec<String> {
    let default = text(Hive::User, WSL_DISTRIBUTIONS, "DefaultDistribution");
    let mut found: Vec<(bool, String)> = Vec::new();
    for guid in subkeys(Hive::User, WSL_DISTRIBUTIONS) {
        let key = format!("{WSL_DISTRIBUTIONS}\\{guid}");
        let installed = dword(Hive::User, &key, "State") == Some(1);
        let Some(name) = text(Hive::User, &key, "DistributionName").filter(|_| installed) else {
            continue;
        };
        if NOT_SHELLS.iter().any(|machinery| name.eq_ignore_ascii_case(machinery)) {
            continue;
        }
        let is_default = default.as_deref().is_some_and(|default| default.eq_ignore_ascii_case(&guid));
        found.push((is_default, name));
    }
    found.sort_by_key(|(is_default, _)| !*is_default);
    found.into_iter().map(|(_, name)| name).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PowerShellCandidate, pick_powershell, read_version};

    fn candidate(path: &str, version: &str) -> PowerShellCandidate {
        let (version, preview) = read_version(version);
        PowerShellCandidate {
            path: path.to_owned(),
            version,
            preview,
        }
    }

    #[test]
    fn versions_read_from_records_and_folders() {
        assert_eq!(read_version("7.4.6"), (vec![7, 4, 6], false));
        assert_eq!(read_version("7.5.0-preview.3"), (vec![7, 5, 0], true));
        assert_eq!(read_version("7-preview"), (vec![7], true));
        assert_eq!(read_version(""), (Vec::new(), false));
    }

    #[test]
    fn the_highest_stable_powershell_wins_and_a_preview_only_alone() {
        let picked = pick_powershell(vec![
            candidate("a", "7.3.0"),
            candidate("b", "7.5.0-preview.1"),
            candidate("c", "7.4.6"),
            candidate("alias", ""),
        ]);
        assert_eq!(picked.as_deref(), Some("c"));
        let previews = pick_powershell(vec![candidate("p1", "7.4.0-preview.1"), candidate("p2", "7.5-preview")]);
        assert_eq!(previews.as_deref(), Some("p2"));
        assert_eq!(pick_powershell(Vec::new()), None);
    }

    #[test]
    fn detection_reads_this_pc_without_starting_anything() {
        let shells = super::detect_shells();
        let paths = [&shells.windows_powershell, &shells.command_prompt, &shells.powershell, &shells.git_bash];
        assert!(paths.iter().copied().flatten().all(|path| std::path::Path::new(path).is_absolute()));
        assert!(!shells.wsl.iter().any(|name| name.eq_ignore_ascii_case("docker-desktop")));
    }
}
