//! Squirrel's installs: an app lives in `<root>\app-<version>\X.exe` and starts
//! through a stub, `<root>\X.exe`, which Start's shortcut targets. The stub
//! outlives updates; the versioned folder does not.

// -- Crate Imports --
use crate::config::reads_as_version;

/// The stub of the Squirrel program at `path`: `<root>\X.exe` for
/// `<root>\app-<version>\X.exe`. `None` for any other path.
pub(in crate::app) fn squirrel_stub(path: &str) -> Option<String> {
    let text = path.trim().replace('/', "\\");
    let segments: Vec<&str> = text.split('\\').collect();
    let [.., folder, file] = segments.as_slice() else {
        return None;
    };
    let versioned = folder.to_lowercase().starts_with("app-") && reads_as_version(&folder.to_lowercase());
    if !versioned || file.is_empty() || segments.len() < 3 {
        return None;
    }
    let kept = segments.len() - 2;
    Some(format!("{}\\{file}", segments[..kept].join("\\")))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::squirrel_stub;

    #[test]
    fn a_versioned_squirrel_folder_maps_to_its_root_stub() {
        let stub = |path| squirrel_stub(path);
        assert_eq!(
            stub(r"C:\Users\a\AppData\Local\Discord\app-1.0.9266\Discord.exe").as_deref(),
            Some(r"C:\Users\a\AppData\Local\Discord\Discord.exe")
        );
        assert_eq!(stub("C:/Apps/Chat/APP-2.1/Chat.exe").as_deref(), Some(r"C:\Apps\Chat\Chat.exe"));
    }

    #[test]
    fn other_paths_have_no_stub() {
        for path in [
            r"C:\Users\a\AppData\Local\Discord\Discord.exe",
            r"C:\Chrome\124.0.6367.91\chrome.exe",
            r"C:\Apps\app-beta\tool.exe",
            r"C:\Apps\app-1.0\sub\tool.exe",
            r"app-1.0\tool.exe",
            r"C:\Apps\app-1.0\",
            "",
        ] {
            assert_eq!(squirrel_stub(path), None, "{path}");
        }
    }
}
