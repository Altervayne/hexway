//! Which app a window belongs to, as one key, and whether a window is a
//! program's: shared by grouping, bar pins, Start's tiles and "New window". A
//! window's app is its AppUserModelID when it carries one, else the program a
//! Store frame hosts, else its own image path, compared ignoring case, so a
//! web app or a Store app is never "the browser" or "the frame host".

// -- Crate Imports --
use super::model::WindowEntry;

/// The prefix Windows may put on a long image path.
const LONG_PATH_PREFIX: &str = "\\\\?\\";

/// A path as compared: its long-path prefix dropped, forward slashes read as
/// backslashes, lower case.
pub(in crate::app) fn normalized_path(path: &str) -> String {
    let path = path.trim();
    let path = path.strip_prefix(LONG_PATH_PREFIX).unwrap_or(path);
    path.replace('/', "\\").to_lowercase()
}

/// The image path that stands for the window's program: the hosted app's for
/// a Store frame, else the window's own process's.
pub(in crate::app) fn program_path(entry: &WindowEntry) -> &str {
    entry
        .identity
        .as_ref()
        .and_then(|identity| identity.hosted_image_path.as_deref())
        .unwrap_or(&entry.process.image_path)
}

/// The window's AppUserModelID, when it carries one.
pub(in crate::app) fn app_user_model_id(entry: &WindowEntry) -> Option<&str> {
    entry
        .identity
        .as_ref()
        .and_then(|identity| identity.app_user_model_id.as_deref())
}

/// The key a window's app is grouped by.
pub(in crate::app) fn app_key(entry: &WindowEntry) -> String {
    match app_user_model_id(entry) {
        Some(id) => format!("id:{}", id.to_lowercase()),
        None => {
            let path = normalized_path(program_path(entry));
            if path.is_empty() {
                format!("window:{}", entry.bits())
            } else {
                format!("path:{path}")
            }
        }
    }
}

/// Whether a window is the program at `path`, already expanded.
pub(in crate::app) fn is_program_window(entry: &WindowEntry, path: &str) -> bool {
    let path = normalized_path(path);
    !path.is_empty() && path == normalized_path(program_path(entry))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{app_key, is_program_window, normalized_path};
    use crate::app::windows::model_tests::entry_of;
    use crate::platform::WindowIdentity;

    #[test]
    fn paths_compare_without_their_prefix_case_or_slash_kind() {
        assert_eq!(
            normalized_path("\\\\?\\C:/Program Files/App.EXE"),
            "c:\\program files\\app.exe"
        );
    }

    #[test]
    fn an_app_id_groups_before_the_program_and_a_frame_groups_by_what_it_hosts() {
        let mut browser = entry_of(1, "C:\\Browser\\browser.exe");
        assert_eq!(app_key(&browser), "path:c:\\browser\\browser.exe");
        browser.identity = Some(WindowIdentity {
            app_user_model_id: Some("Web.App".to_owned()),
            hosted_image_path: None,
            explorer_folder: None,
        });
        assert_eq!(app_key(&browser), "id:web.app");
        let mut frame = entry_of(2, "C:\\Windows\\System32\\ApplicationFrameHost.exe");
        frame.identity = Some(WindowIdentity {
            app_user_model_id: None,
            hosted_image_path: Some("C:\\Apps\\Calc.exe".to_owned()),
            explorer_folder: None,
        });
        assert_eq!(app_key(&frame), "path:c:\\apps\\calc.exe");
        assert!(is_program_window(&frame, "c:\\APPS\\calc.exe"));
    }
}
