//! Windows' own choice of which tray icons show on its taskbar, read live
//! and never copied: an icon the person promoted there starts on Hexway's
//! bar until they place it themselves. Windows keeps one entry per icon it
//! has seen, naming the program, the icon's id or its GUID, and whether it
//! is promoted. An entry names a GUID or an id, never both; a GUID entry
//! matches on the GUID alone, an id entry on the id and the program.

/// One entry of Windows' list, as read, its program's known folder resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PromotedEntry {
    pub(crate) program: String,
    pub(crate) uid: Option<u32>,
    pub(crate) guid: Option<u128>,
    pub(crate) promoted: bool,
}

/// Whether Windows shows the icon of `program` named by `uid`, or by `guid`
/// when it has one, on its taskbar.
pub(crate) fn windows_promotes(entries: &[PromotedEntry], program: Option<&str>, uid: u32, guid: Option<u128>) -> bool {
    let comparable = |path: &str| path.trim().replace('/', "\\").to_lowercase();
    entries.iter().filter(|entry| entry.promoted).any(|entry| match (guid, entry.guid) {
        (Some(guid), Some(listed)) => guid == listed,
        (None, None) => {
            entry.uid == Some(uid) && program.is_some_and(|program| comparable(program) == comparable(&entry.program))
        }
        _ => false,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PromotedEntry, windows_promotes};

    fn entry(program: &str, uid: Option<u32>, guid: Option<u128>, promoted: bool) -> PromotedEntry {
        PromotedEntry { program: program.to_owned(), uid, guid, promoted }
    }

    #[test]
    fn an_id_entry_matches_its_id_and_program_and_a_guid_entry_its_guid() {
        let entries = [
            entry("C:\\Apps\\Chat.exe", Some(1), None, true),
            entry("C:\\Apps\\Sync.exe", None, Some(42), true),
            entry("C:\\Apps\\Vpn.exe", Some(3), None, false),
        ];
        assert!(windows_promotes(&entries, Some("c:/apps/chat.EXE"), 1, None));
        assert!(!windows_promotes(&entries, Some("C:\\Apps\\Chat.exe"), 2, None), "another id");
        assert!(!windows_promotes(&entries, Some("C:\\Other\\Chat.exe"), 1, None), "another program");
        assert!(!windows_promotes(&entries, None, 1, None), "no program, no match by id");
        assert!(windows_promotes(&entries, Some("D:\\Moved\\Sync.exe"), 9, Some(42)), "a GUID ignores the program");
        assert!(!windows_promotes(&entries, Some("C:\\Apps\\Vpn.exe"), 3, None), "listed but not promoted");
        assert!(!windows_promotes(&entries, Some("C:\\Apps\\Chat.exe"), 1, Some(7)), "a GUID icon never matches by id");
    }
}
