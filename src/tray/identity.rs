//! Who an icon belongs to: the process that owns its window, stamped with
//! when that process started so a reused id names someone else, and the
//! name an icon goes by while it lives, its GUID when it has one, else its
//! owner window and id. Which process owns a window, and which program a
//! process runs, are asked through `TrayFacts`, the seam a tray window fills
//! with the system's answers and the tests with a table.

// -- Crate Imports --
use super::text::SenderPath;

/// A process as the tray knows it: its id and when it started, in 100 ns
/// ticks since 1601.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ProcessStamp {
    pub(crate) id: u32,
    pub(crate) started: u64,
}

/// A 32-bit handle value as this process holds handles: a handle from
/// another process arrives as 32 bits, and a 32-bit app's is zero-extended,
/// so both are sign-extended alike.
pub(crate) fn handle_bits(value: u32) -> isize {
    value as i32 as isize
}

/// The name an icon goes by while it lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum LiveIconKey {
    /// The app's own GUID for its icon.
    Guid(u128),
    /// The owner window's handle bits and the app's id for the icon.
    Window { owner: u32, uid: u32 },
}

impl LiveIconKey {
    /// The key a message naming `owner`, `uid` and `guid` reaches.
    pub(crate) fn of(owner: u32, uid: u32, guid: Option<u128>) -> LiveIconKey {
        match guid {
            Some(guid) => LiveIconKey::Guid(guid),
            None => LiveIconKey::Window { owner, uid },
        }
    }
}

/// What the tray asks the system about the windows and processes a message
/// names.
pub(crate) trait TrayFacts {
    /// The process `window` belongs to, while it is a window.
    fn owner_of(&self, window: u32) -> Option<ProcessStamp>;
    /// Whether `program`, as the sending process wrote it, is the image
    /// `process` runs.
    fn runs_program(&self, process: ProcessStamp, program: &SenderPath) -> bool;
    /// The process of the window the message came with (`WM_COPYDATA`'s
    /// `wParam`), when it names one. It is the sender's word, not a proof:
    /// no window message proves which process sent it.
    fn sender(&self) -> Option<u32> {
        None
    }
}

/// Whether `sent`, a program path as a sender wrote it, names `image`, the
/// path a process reports for itself. A sender's shell writes a known
/// folder as its GUID in braces; `resolve` turns that prefix into the
/// folder, and one it cannot resolve compares by file name alone. Case and
/// separators never matter.
pub(crate) fn same_program(image: &str, sent: &str, resolve: &dyn Fn(&str) -> Option<String>) -> bool {
    let comparable = |path: &str| path.trim().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let file_name = |path: &str| comparable(path).rsplit('\\').next().unwrap_or_default().to_owned();
    let image = comparable(image);
    if image.is_empty() {
        return false;
    }
    let sent = sent.trim();
    if let Some(rest) = sent.strip_prefix('{') {
        let Some((folder, tail)) = rest.split_once('}') else {
            return false;
        };
        return match resolve(&format!("{{{folder}}}")) {
            Some(root) => comparable(&format!("{root}{tail}")) == image,
            None => !file_name(tail).is_empty() && file_name(tail) == file_name(&image),
        };
    }
    comparable(sent) == image
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LiveIconKey, same_program};

    fn windows_folder(folder: &str) -> Option<String> {
        (folder == "{F38BF404-1D43-42F2-9305-67DE0B28FC23}").then(|| "C:\\Windows".to_owned())
    }

    #[test]
    fn a_guid_names_the_icon_whatever_its_window() {
        assert_eq!(LiveIconKey::of(7, 1, Some(9)), LiveIconKey::Guid(9));
        assert_eq!(LiveIconKey::of(7, 1, None), LiveIconKey::Window { owner: 7, uid: 1 });
        assert_ne!(LiveIconKey::of(7, 1, None), LiveIconKey::of(8, 1, None));
    }

    #[test]
    fn a_program_matches_its_image_ignoring_case_and_separators() {
        let none = |_: &str| None;
        assert!(same_program("C:\\Tools\\App.exe", "c:/tools/app.EXE", &none));
        assert!(!same_program("C:\\Tools\\App.exe", "C:\\Other\\App.exe", &none));
        assert!(!same_program("", "C:\\Tools\\App.exe", &none), "an unread image matches nothing");
    }

    #[test]
    fn a_known_folder_prefix_resolves_or_falls_back_to_the_file_name() {
        let sent = "{F38BF404-1D43-42F2-9305-67DE0B28FC23}\\explorer.exe";
        assert!(same_program("C:\\Windows\\explorer.exe", sent, &windows_folder));
        assert!(!same_program("D:\\Windows\\explorer.exe", sent, &windows_folder));
        let unknown = "{00000000-0000-0000-0000-000000000001}\\explorer.exe";
        assert!(same_program("D:\\Windows\\Explorer.EXE", unknown, &windows_folder));
        assert!(!same_program("C:\\Windows\\notepad.exe", unknown, &windows_folder));
        assert!(!same_program("C:\\Windows\\explorer.exe", "{broken\\explorer.exe", &windows_folder));
    }
}
