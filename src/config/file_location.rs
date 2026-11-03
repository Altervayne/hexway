//! Which paths may offer "Open file location": a path that names a place on
//! disk Explorer can show. A bare name, a URI and a relative path name no
//! place; a packaged app's folder (`Program Files\WindowsApps`, or a drive's
//! own `WindowsApps`) is one Explorer cannot browse; the Store frame host runs
//! every Store window and names no app. None of them offers it. The user's own
//! `WindowsApps` folder of execution aliases is an ordinary folder. Pure std;
//! the check reads the text alone and never the disk.

// -- Crate Imports --
use super::environment::expand_environment_variables;

/// The Store frame host's file name. The window list keeps its own copy of
/// the name; this layer sees nothing above it.
const FRAME_HOST_FILE: &str = "applicationframehost.exe";

/// The folder a program path points into, shown with the file selected: the
/// path with its `%VAR%` references expanded and its slashes read as
/// backslashes, or `None` when it names no place Explorer can show.
pub fn location_of(path: &str) -> Option<String> {
    location_with(path, expand_environment_variables)
}

/// `location_of` with an injected expansion.
fn location_with(path: &str, expand: impl Fn(&str) -> String) -> Option<String> {
    let text = expand(path).trim().replace('/', r"\");
    if !is_rooted(&text) || in_packaged_apps(&text) || is_frame_host(&text) {
        return None;
    }
    Some(text)
}

/// A drive path or a UNC path (which includes `\\?\`). A reference left
/// unexpanded is not rooted, so it falls out here.
fn is_rooted(path: &str) -> bool {
    let bytes = path.as_bytes();
    let on_drive = bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\';
    on_drive || path.starts_with(r"\\")
}

/// In the packages folder: `WindowsApps` directly under a `Program Files`
/// folder, or under a drive's root. Case-blind, `\\?\` prefix dropped.
fn in_packaged_apps(path: &str) -> bool {
    let folded = path.to_lowercase();
    let plain = folded.strip_prefix(r"\\?\").unwrap_or(&folded);
    plain.contains(r"\program files\windowsapps\")
        || plain.get(1..).is_some_and(|rest| rest.starts_with(r":\windowsapps\"))
}

/// The Store frame host's own program.
fn is_frame_host(path: &str) -> bool {
    path.to_lowercase().ends_with(&format!(r"\{FRAME_HOST_FILE}"))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::location_with;

    fn expand(text: &str) -> String {
        text.replace("%PROGRAMS%", r"C:\Programs")
    }

    fn location(path: &str) -> Option<String> {
        location_with(path, expand)
    }

    #[test]
    fn a_drive_a_unc_and_a_verbatim_path_keep_the_row() {
        assert_eq!(location(r"C:\Tools\a.exe").as_deref(), Some(r"C:\Tools\a.exe"));
        assert_eq!(location("d:/Tools/a.exe").as_deref(), Some(r"d:\Tools\a.exe"), "slashes read as backslashes");
        assert_eq!(location(r"\\server\share\a.exe").as_deref(), Some(r"\\server\share\a.exe"));
        assert_eq!(location(r"\\?\C:\Tools\a.exe").as_deref(), Some(r"\\?\C:\Tools\a.exe"));
    }

    #[test]
    fn a_variable_path_is_expanded() {
        assert_eq!(location(r"%PROGRAMS%\a.exe").as_deref(), Some(r"C:\Programs\a.exe"));
    }

    #[test]
    fn a_variable_that_stays_unset_names_no_place() {
        assert_eq!(location(r"%NOPE%\a.exe"), None);
    }

    #[test]
    fn what_names_no_place_is_dropped() {
        assert_eq!(location(""), None);
        assert_eq!(location("   "), None);
        assert_eq!(location("notepad.exe"), None);
        assert_eq!(location("steam://rungameid/1"), None);
        assert_eq!(location(r"Tools\a.exe"), None);
        assert_eq!(location(r"C:a.exe"), None);
        assert_eq!(location("shell:AppsFolder\\Some.App_x!App"), None);
    }

    #[test]
    fn a_packaged_apps_folder_is_dropped_in_any_spelling() {
        assert_eq!(location(r"C:\Program Files\WindowsApps\Pkg_1\app.exe"), None);
        assert_eq!(location(r"c:\program files\windowsapps\pkg_1\app.exe"), None);
        assert_eq!(location("C:/Program Files/WindowsApps/Pkg_1/app.exe"), None);
        assert_eq!(location(r"\\?\C:\Program Files\WindowsApps\Pkg_1\app.exe"), None);
        assert_eq!(location(r"D:\WindowsApps\Pkg_1\app.exe"), None, "a packages folder on another drive");
        assert_eq!(location(r"\\?\d:\windowsapps\Pkg_1\app.exe"), None);
    }

    #[test]
    fn an_execution_alias_and_a_folder_that_only_resembles_the_packaged_one_are_kept() {
        let alias = r"C:\Users\me\AppData\Local\Microsoft\WindowsApps\wt.exe";
        assert_eq!(location(alias).as_deref(), Some(alias));
        assert!(location(r"C:\Tools\WindowsAppsX\a.exe").is_some());
        assert!(location(r"C:\Tools\WindowsApps\a.exe").is_some());
        assert!(location(r"C:\Program Files\Tools\WindowsApps\a.exe").is_some());
    }

    #[test]
    fn the_store_frame_host_names_no_app() {
        assert_eq!(location(r"C:\Windows\System32\ApplicationFrameHost.exe"), None);
        assert_eq!(location("c:/windows/system32/applicationframehost.EXE"), None);
        assert!(location(r"C:\Tools\ApplicationFrameHost.exe.bak").is_some());
    }
}
