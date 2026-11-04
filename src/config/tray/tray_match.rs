//! Which record is a live icon's. A GUID names its icon alone, across
//! versions and folders. An id names it together with its app. Apps that
//! install each version into a folder of its own (`app-1.0.9165`,
//! `124.0.6367.91`) would lose their place on every update, so a `path:`
//! record that does not match exactly still matches when the slot is the
//! same, the file names are the same, and the two paths differ in exactly
//! one folder that reads as a version in both. Nothing else is fuzzy, and a
//! record matched that way is never rewritten for it.

// -- Crate Imports --
use super::tray_icon::{TrayIconRecord, TraySlot};
use crate::config::environment::expand_environment_variables;
use crate::config::start::AppIconTarget;

/// What a live icon is, for finding its record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayIdentity {
    pub slot: TraySlot,
    /// Its app, when known: the program that added it.
    pub app: Option<AppIconTarget>,
}

/// The record for `identity`: an exact match first, then the
/// version-tolerant one.
pub fn tray_record_for<'a>(records: &'a [TrayIconRecord], identity: &TrayIdentity) -> Option<&'a TrayIconRecord> {
    let exact = records.iter().find(|record| match (record.slot, identity.slot) {
        (TraySlot::Guid(one), TraySlot::Guid(two)) => one == two,
        (TraySlot::Uid(one), TraySlot::Uid(two)) => {
            one == two && matches!((&record.app, &identity.app), (Some(mine), Some(live)) if mine.same_as(live))
        }
        _ => false,
    });
    exact.or_else(|| {
        let Some(AppIconTarget::Path(live)) = &identity.app else {
            return None;
        };
        records.iter().find(|record| match (record.slot, &record.app) {
            (TraySlot::Uid(_), Some(AppIconTarget::Path(written))) if record.slot == identity.slot => {
                versions_apart(written, live)
            }
            _ => false,
        })
    })
}

/// Whether two program paths name one program in two versioned folders.
pub(crate) fn versions_apart(one: &str, two: &str) -> bool {
    let segments = |path: &str| -> Vec<String> {
        expand_environment_variables(path.trim())
            .replace('/', "\\")
            .trim_end_matches('\\')
            .split('\\')
            .map(str::to_lowercase)
            .collect()
    };
    let (one, two) = (segments(one), segments(two));
    if one.len() != two.len() || one.len() < 2 || one.last() != two.last() {
        return false;
    }
    let differing: Vec<usize> = (0..one.len()).filter(|index| one[*index] != two[*index]).collect();
    match differing.as_slice() {
        [index] => *index + 1 < one.len() && reads_as_version(&one[*index]) && reads_as_version(&two[*index]),
        _ => false,
    }
}

/// `app-` then digits and dots, or digits and dots alone with a dot.
pub(crate) fn reads_as_version(segment: &str) -> bool {
    let digits_and_dots = |text: &str| {
        !text.is_empty()
            && text.chars().all(|character| character.is_ascii_digit() || character == '.')
            && text.chars().next().is_some_and(|first| first.is_ascii_digit())
    };
    match segment.strip_prefix("app-") {
        Some(version) => digits_and_dots(version),
        None => digits_and_dots(segment) && segment.contains('.'),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TrayIdentity, reads_as_version, tray_record_for, versions_apart};
    use crate::config::start::AppIconTarget;
    use crate::config::store_from_text;
    use crate::config::tray::TraySlot;

    fn path(text: &str) -> Option<AppIconTarget> {
        Some(AppIconTarget::Path(text.to_owned()))
    }

    #[test]
    fn a_guid_record_matches_on_its_guid_alone_and_an_id_record_with_its_app() {
        let store = store_from_text(
            "[tray_icon.a]\nguid = {7820AE78-23E3-4229-82C1-E41CB67D5B9C}\nplace = bar\n\n\
             [tray_icon.b]\napp = path:C:\\Apps\\Chat.exe\nuid = 1\nplace = hidden\n",
        );
        let records = store.tray_icons();
        let guid = crate::config::tray::parse_guid("{7820AE78-23E3-4229-82C1-E41CB67D5B9C}").expect("a guid");
        let by_guid = TrayIdentity { slot: TraySlot::Guid(guid), app: path("D:\\Anywhere\\x.exe") };
        assert_eq!(tray_record_for(records, &by_guid).map(|record| record.id.as_str()), Some("a"));
        let chat = TrayIdentity { slot: TraySlot::Uid(1), app: path("c:/apps/chat.EXE") };
        assert_eq!(tray_record_for(records, &chat).map(|record| record.id.as_str()), Some("b"));
        let other_id = TrayIdentity { slot: TraySlot::Uid(2), app: path("C:\\Apps\\Chat.exe") };
        assert!(tray_record_for(records, &other_id).is_none());
        let no_app = TrayIdentity { slot: TraySlot::Uid(1), app: None };
        assert!(tray_record_for(records, &no_app).is_none());
    }

    #[test]
    fn an_update_into_a_new_version_folder_keeps_its_place() {
        let store = store_from_text(
            "[tray_icon.a]\napp = path:%LOCALAPPDATA%\\Discord\\app-1.0.9165\\Discord.exe\nuid = 1\nplace = bar\n",
        );
        let updated = TrayIdentity { slot: TraySlot::Uid(1), app: path("%LOCALAPPDATA%\\Discord\\app-1.0.9170\\Discord.exe") };
        assert!(tray_record_for(store.tray_icons(), &updated).is_some());
        let other_slot = TrayIdentity { slot: TraySlot::Uid(2), ..updated.clone() };
        assert!(tray_record_for(store.tray_icons(), &other_slot).is_none());
    }

    #[test]
    fn only_one_versioned_folder_may_differ_and_the_file_name_must_not() {
        assert!(versions_apart("C:\\Apps\\Edge\\124.0.6367.91\\edge.exe", "C:\\Apps\\Edge\\125.0.1\\edge.exe"));
        assert!(!versions_apart("C:\\Apps\\Edge\\124.0\\edge.exe", "C:\\Apps\\Edge\\125.0\\msedge.exe"));
        assert!(!versions_apart("C:\\A\\1.0\\2.0\\x.exe", "C:\\B\\1.1\\2.0\\x.exe"), "two folders differ");
        assert!(!versions_apart("C:\\Apps\\1.0\\x.exe", "C:\\Apps\\beta\\x.exe"), "one side is no version");
        assert!(!versions_apart("C:\\Apps\\x\\a.exe", "C:\\Apps\\x\\a.exe"), "nothing differs");
        assert!(!versions_apart("C:\\Apps\\12\\x.exe", "C:\\Apps\\13\\x.exe"), "digits alone need a dot");
    }

    #[test]
    fn a_version_folder_is_app_dash_digits_or_dotted_digits() {
        for version in ["app-1.0.9165", "app-2", "1.0.9165", "124.0.6367.91"] {
            assert!(reads_as_version(version), "{version}");
        }
        for not in ["app-", "app-x", "12", ".5", "1.0-beta", "v1.0", ""] {
            assert!(!reads_as_version(not), "{not}");
        }
    }
}
