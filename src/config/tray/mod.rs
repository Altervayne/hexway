//! The tray in `settings.ini`: `[tray]`, the shortcut to its keyboard
//! panel, and the records `[tray_icon.<id>]`, where the person placed an
//! icon, read, matched to the live icons and written only when the person
//! moves one. The live tray itself is memory only.

// Submodules.
mod guid_text;
mod tray_edits;
mod tray_icon;
mod tray_keys;
mod tray_match;

pub use guid_text::parse_guid;
pub use tray_edits::{tray_default_operations, tray_move_operations};
pub use tray_icon::{TrayIconRecord, TrayPlace, TraySlot};
pub(in crate::config) use tray_icon::read_tray_icons;
pub use tray_keys::{EffectiveTray, TrayLayer};
pub(in crate::config) use tray_keys::{KEY_TRAY_HOTKEY, SECTION_TRAY, read_tray_section};
pub use tray_match::{TrayIdentity, tray_record_for};
pub(crate) use tray_match::{reads_as_version, versions_apart};

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TrayPlace, TraySlot};
    use crate::config::store_from_text;

    #[test]
    fn a_record_reads_its_slot_place_and_order_and_reports_what_it_lacks() {
        let mut diagnostics = Vec::new();
        let store = crate::config::settings::SettingsStore::from_bytes(
            Some(
                b"[tray_icon.a]\napp = path:C:\\Apps\\Chat.exe\nuid = 1\nplace = Bar\norder = 2\n\n\
                  [tray_icon.b]\nguid = {7820AE78-23E3-4229-82C1-E41CB67D5B9C}\nuid = 3\nplace = sideways\n\n\
                  [tray_icon.c]\nplace = bar\n\n\
                  [tray_icon.d]\nuid = 4\nplace = bar\n\n\
                  [tray_icon.e]\napp = path:c:/apps/chat.exe\nuid = 1\nplace = hidden\n",
            ),
            &mut diagnostics,
        )
        .expect("decodes");
        let records = store.tray_icons();
        let ids: Vec<&str> = records.iter().map(|record| record.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"], "no slot, no app beside an id, and a second record are not used");
        assert_eq!((records[0].slot, records[0].place, records[0].order), (TraySlot::Uid(1), Some(TrayPlace::Bar), Some(2)));
        assert!(matches!(records[1].slot, TraySlot::Guid(_)));
        assert_eq!(records[1].place, None, "a place it cannot read: the default place");
        let lines: Vec<usize> = diagnostics.iter().map(|diagnostic| diagnostic.line_number).collect();
        assert!(lines.len() >= 5, "{lines:?}");
    }

    #[test]
    fn past_two_hundred_and_fifty_six_records_the_rest_are_kept_unused() {
        let mut text = String::new();
        for index in 0..260 {
            text.push_str(&format!("[tray_icon.r{index}]\napp = path:C:\\R{index}.exe\nuid = 1\nplace = bar\n\n"));
        }
        let store = store_from_text(&text);
        assert_eq!(store.tray_icons().len(), 256);
        assert_eq!(store.line_texts().iter().filter(|line| line.starts_with("[tray_icon.")).count(), 260);
    }

    #[test]
    fn tray_icon_is_its_own_record_class_and_its_look_alikes_are_not() {
        use crate::config::records::{RecordClass, record_class_of};
        assert_eq!(record_class_of("tray_icon.3fa20c71"), Some(RecordClass::TrayIcon));
        assert_eq!(record_class_of("TRAY_ICON.x"), Some(RecordClass::TrayIcon));
        assert_eq!(record_class_of("tray"), None);
        assert_eq!(record_class_of("tray.x"), None);
        assert_eq!(record_class_of("trayicon.x"), None);
    }
}
