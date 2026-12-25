//! What of a copy may be read, decided from what is known without reading
//! it: nothing, its text alone, or every kind the person keeps. Every owner of
//! the clipboard and every program in front seen since the copy began counts:
//! one that is excluded leaves the copy out, though it has closed since. A
//! copy nobody was ever seen to own is kept, with no source, unless a program
//! in front is excluded or it is an earlier copy left out (`last_copy`): many
//! tools copy without a window, and losing those would look like a fault.

// -- Crate Imports --
use super::owner::{Origin, file_name};
use super::source::ClipboardFormat;
use crate::platform::foreign::is_listed_program;

/// The programs that put another PC's clipboard on this one, inside a remote
/// session and beside one. Each format read from them crosses the network.
const REMOTE_DESKTOP_PROGRAMS: [&str; 2] = ["rdpclip.exe", "mstsc.exe"];

/// What the watch reads, and from whom. The default keeps nothing but text,
/// and none longer than zero bytes.
#[derive(Clone, Default)]
pub struct WatchRules {
    /// Nothing is read while this is set.
    pub paused: bool,
    pub keep_rich: bool,
    pub keep_images: bool,
    pub keep_files: bool,
    /// The most bytes of one format kept.
    pub most_item_bytes: usize,
    /// The programs whose copies are never read: file names or full paths, in
    /// any case.
    pub excluded: Vec<String>,
}

/// The kinds of a copy that may be read; its text always may.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ReadSet {
    pub(super) rich: bool,
    pub(super) images: bool,
    pub(super) files: bool,
}

impl ReadSet {
    pub(super) const EVERYTHING: ReadSet = ReadSet { rich: true, images: true, files: true };
    pub(super) const TEXT_ONLY: ReadSet = ReadSet { rich: false, images: false, files: false };

    /// What both allow.
    pub(super) fn and(self, other: ReadSet) -> ReadSet {
        ReadSet { rich: self.rich && other.rich, images: self.images && other.images, files: self.files && other.files }
    }

    pub(super) fn allows(self, format: ClipboardFormat) -> bool {
        match format {
            ClipboardFormat::Text => true,
            ClipboardFormat::Html | ClipboardFormat::Rtf => self.rich,
            ClipboardFormat::Png | ClipboardFormat::DibV5 | ClipboardFormat::Dib => self.images,
            ClipboardFormat::Files => self.files,
        }
    }
}

/// What may be read of a copy from `origin`, `None` for nothing at all.
/// `marked` is whether its program asked for it not to be recorded. A program
/// that cannot be named is on no list, so its copies are read.
pub(super) fn decide(rules: &WatchRules, marked: bool, origin: &Origin) -> Option<ReadSet> {
    let excluded: Vec<String> = rules.excluded.iter().map(|program| program.to_lowercase()).collect();
    let mut programs = origin.owner_programs().chain(&origin.fronts);
    if rules.paused || marked || programs.any(|program| is_listed_program(&excluded, &program.to_lowercase())) {
        return None;
    }
    let remote = origin.remote_session
        || origin.owner_programs().any(|owner| is_remote_desktop(owner))
        || origin.owner_programs().next().is_none() && origin.fronts.iter().any(|front| is_remote_desktop(front));
    Some(if remote {
        ReadSet::TEXT_ONLY
    } else {
        ReadSet { rich: rules.keep_rich, images: rules.keep_images, files: rules.keep_files }
    })
}

fn is_remote_desktop(program: &str) -> bool {
    REMOTE_DESKTOP_PROGRAMS.iter().any(|name| file_name(program).eq_ignore_ascii_case(name))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Origin, ReadSet, WatchRules, decide};
    use crate::platform::clipboard_watch::owner::Owner;

    const NOTEPAD: &str = r"C:\Windows\notepad.exe";
    const VAULT: &str = r"C:\Program Files\Vault\Vault.exe";
    const EVERYTHING: ReadSet = ReadSet { rich: true, images: true, files: true };

    fn keeping_all() -> WatchRules {
        WatchRules { keep_rich: true, keep_images: true, keep_files: true, ..WatchRules::default() }
    }

    fn from(owner: Option<&str>, fronts: &[&str]) -> Origin {
        Origin {
            owners: owner
                .map(|path| Owner { window: 1, process: 1, program: Some(path.to_owned()) })
                .into_iter()
                .collect(),
            fronts: fronts.iter().map(|front| (*front).to_owned()).collect(),
            remote_session: false,
        }
    }

    #[test]
    fn a_plain_copy_is_read_in_every_kept_kind_and_a_paused_or_marked_one_not_at_all() {
        let origin = from(Some(NOTEPAD), &[NOTEPAD]);
        assert_eq!(decide(&keeping_all(), false, &origin), Some(EVERYTHING));
        assert_eq!(decide(&keeping_all(), true, &origin), None);
        assert_eq!(decide(&WatchRules { paused: true, ..keeping_all() }, false, &origin), None);
    }

    #[test]
    fn an_excluded_owner_or_front_each_leaves_the_copy_out() {
        for listed in ["vault.exe", "VAULT.EXE", VAULT] {
            let rules = WatchRules { excluded: vec![listed.to_owned()], ..keeping_all() };
            for origin in [
                from(Some(VAULT), &[NOTEPAD]),
                from(Some(NOTEPAD), &[VAULT]),
                from(Some(NOTEPAD), &[NOTEPAD, VAULT]),
                from(None, &[VAULT]),
                from(Some(VAULT), &[]),
            ] {
                assert_eq!(decide(&rules, false, &origin), None, "{listed}");
            }
            assert_eq!(decide(&rules, false, &from(Some(NOTEPAD), &[NOTEPAD])), Some(EVERYTHING), "{listed}");
        }
    }

    #[test]
    fn an_exclusion_matches_an_accented_name_in_any_case() {
        let rules = WatchRules { excluded: vec!["\u{c9}toile.exe".to_owned()], ..keeping_all() };
        for path in ["C:\\a\\\u{c9}toile.exe", "C:\\a\\\u{e9}TOILE.EXE"] {
            assert_eq!(decide(&rules, false, &from(Some(path), &[])), None);
        }
    }

    #[test]
    fn every_owner_seen_counts_and_the_last_is_the_source() {
        let rules = WatchRules { excluded: vec!["vault.exe".to_owned()], ..keeping_all() };
        let mut origin = from(Some(VAULT), &[]);
        origin.owners.extend(from(Some(NOTEPAD), &[]).owners);
        assert_eq!(decide(&rules, false, &origin), None);
        assert_eq!(origin.source().as_deref(), Some("notepad.exe"));
        assert_eq!(from(None, &[NOTEPAD]).source(), None, "the front is not the source");
        let unreadable = Origin { owners: vec![Owner { window: 1, process: 1, program: None }], ..Origin::default() };
        assert_eq!((decide(&rules, false, &unreadable), unreadable.source()), (Some(EVERYTHING), None));
    }

    #[test]
    fn an_unknown_owner_is_read() {
        let rules = WatchRules { excluded: vec!["vault.exe".to_owned()], ..keeping_all() };
        assert_eq!(decide(&rules, false, &from(None, &[])), Some(EVERYTHING));
        assert_eq!(decide(&rules, false, &from(None, &[NOTEPAD])), Some(EVERYTHING));
    }

    #[test]
    fn each_kind_follows_its_own_switch() {
        let origin = from(Some(NOTEPAD), &[]);
        assert_eq!(decide(&WatchRules::default(), false, &origin), Some(ReadSet::TEXT_ONLY));
        for (rules, set) in [
            (WatchRules { keep_rich: true, ..WatchRules::default() }, ReadSet { rich: true, ..ReadSet::TEXT_ONLY }),
            (WatchRules { keep_images: true, ..WatchRules::default() }, ReadSet { images: true, ..ReadSet::TEXT_ONLY }),
            (WatchRules { keep_files: true, ..WatchRules::default() }, ReadSet { files: true, ..ReadSet::TEXT_ONLY }),
        ] {
            assert_eq!(decide(&rules, false, &origin), Some(set));
        }
    }

    #[test]
    fn a_copy_from_another_pc_is_text_only() {
        for owner in [r"C:\Windows\System32\rdpclip.exe", r"C:\Windows\System32\MSTSC.EXE"] {
            assert_eq!(decide(&keeping_all(), false, &from(Some(owner), &[NOTEPAD])), Some(ReadSet::TEXT_ONLY));
            assert_eq!(decide(&keeping_all(), false, &from(None, &[owner])), Some(ReadSet::TEXT_ONLY), "owner unknown");
            assert_eq!(decide(&keeping_all(), false, &from(Some(NOTEPAD), &[owner])), Some(EVERYTHING), "a local copy");
            let excluded = WatchRules { excluded: vec!["rdpclip.exe".to_owned(), "mstsc.exe".to_owned()], ..keeping_all() };
            assert_eq!(decide(&excluded, false, &from(Some(owner), &[])), None, "an exclusion still wins");
        }
        let inside = Origin { remote_session: true, ..from(Some(NOTEPAD), &[NOTEPAD]) };
        assert_eq!(decide(&keeping_all(), false, &inside), Some(ReadSet::TEXT_ONLY));
        assert_eq!(decide(&keeping_all(), true, &inside), None);
    }
}
