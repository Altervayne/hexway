//! Moving a tray icon, as store operations. Icons with a record sort by its
//! order within their place, before every icon with none, which follow in
//! the order they arrived. So that a move lands where the person dropped it,
//! the place it joins gets records, in its new order, for the moved icon and
//! every icon before the last one already ordered there or before the moved
//! one; the place it left keeps its records' order, renumbered 1 to n. A
//! record is never written for an icon whose program is unknown and that
//! has no GUID, and none past the cap. Giving an icon back its default place
//! removes its record, and nothing else.

// -- Crate Imports --
use super::guid_text::guid_text;
use super::tray_icon::{MOST_TRAY_RECORDS, TrayPlace, TraySlot};
use super::tray_match::{TrayIdentity, tray_record_for};
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{IdDrawer, IdSource};

/// The operations that place the icon at `moved` in `joined_icons`, the
/// place `joined` in its new order, with `left` the place it came from in
/// its order after the move (empty for a move within one place).
pub fn tray_move_operations(
    store: &SettingsStore,
    (joined, joined_icons, moved): (TrayPlace, &[TrayIdentity], usize),
    left: &[TrayIdentity],
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Vec<StoreOperation> {
    let records = store.tray_icons();
    let ordered = |identity: &TrayIdentity| tray_record_for(records, identity).is_some_and(|record| record.order.is_some());
    let last_ordered = joined_icons.iter().rposition(ordered).unwrap_or(0);
    let reach = moved.max(last_ordered).min(joined_icons.len().saturating_sub(1));
    let mut ids = IdDrawer::new(source, store.start().span_names(), held_ids);
    let mut count = records.len();
    let mut operations = Vec::new();
    let mut order = 0;
    for identity in joined_icons.iter().take(reach + 1) {
        let wanted_order = order + 1;
        match tray_record_for(records, identity) {
            Some(record) => {
                let section = record.record_name();
                if record.place != Some(joined) {
                    operations.push(set(&section, "place", joined.token()));
                }
                if record.order != Some(wanted_order) {
                    operations.push(set(&section, "order", &wanted_order.to_string()));
                }
            }
            None => {
                let Some(lines) = new_record_lines(identity, joined, wanted_order) else {
                    continue;
                };
                if count >= MOST_TRAY_RECORDS {
                    continue;
                }
                count += 1;
                let section = format!("tray_icon.{}", ids.draw());
                let mut written = vec![format!("[{section}]")];
                written.extend(lines);
                operations.push(StoreOperation::InsertRecord { section, lines: written, after: None });
            }
        }
        order = wanted_order;
    }
    let mut left_order = 0;
    for identity in left {
        let Some(record) = tray_record_for(records, identity).filter(|record| record.order.is_some()) else {
            continue;
        };
        left_order += 1;
        if record.order != Some(left_order) {
            operations.push(set(&record.record_name(), "order", &left_order.to_string()));
        }
    }
    operations
}

/// The operations that give the icon `identity` back its default place: the
/// record in use goes. A second record for the icon, kept unused in the
/// file, is left alone and takes over, as the file then says.
pub fn tray_default_operations(store: &SettingsStore, identity: &TrayIdentity) -> Vec<StoreOperation> {
    tray_record_for(store.tray_icons(), identity)
        .map(|record| StoreOperation::RemoveRecord { section: record.record_name() })
        .into_iter()
        .collect()
}

/// The key lines of a new record, or `None` for an icon with no GUID whose
/// program is unknown.
fn new_record_lines(identity: &TrayIdentity, place: TrayPlace, order: u32) -> Option<Vec<String>> {
    let mut lines = Vec::new();
    if let Some(app) = &identity.app {
        lines.push(format!("app = {}", app.to_text()));
    }
    match identity.slot {
        TraySlot::Guid(guid) => lines.push(format!("guid = {}", guid_text(guid))),
        TraySlot::Uid(_) if identity.app.is_none() => return None,
        TraySlot::Uid(uid) => lines.push(format!("uid = {uid}")),
    }
    lines.push(format!("place = {}", place.token()));
    lines.push(format!("order = {order}"));
    Some(lines)
}

fn set(section: &str, key: &str, value: &str) -> StoreOperation {
    StoreOperation::SetKey { section: section.to_owned(), key: key.to_owned(), value: value.to_owned() }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::tray_move_operations;
    use crate::config::start::{AppIconTarget, IdSource};
    use crate::config::store_from_text;
    use crate::config::tray::{TrayIdentity, TrayPlace, TraySlot, tray_record_for};

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn icon(program: &str, uid: u32) -> TrayIdentity {
        TrayIdentity { slot: TraySlot::Uid(uid), app: Some(AppIconTarget::Path(format!("C:\\Apps\\{program}.exe"))) }
    }

    /// Each icon's place and order once `operations` apply.
    fn placed(text: &str, operations: &[crate::config::StoreOperation], icons: &[TrayIdentity]) -> Vec<Option<(TrayPlace, Option<u32>)>> {
        let (store, _) = store_from_text(text).with_operations(operations).expect("applies");
        icons
            .iter()
            .map(|identity| tray_record_for(store.tray_icons(), identity).map(|record| (record.place.expect("a place"), record.order)))
            .collect()
    }

    #[test]
    fn a_first_move_writes_one_record_and_never_one_for_an_icon_merely_arriving() {
        let (chat, sync) = (icon("Chat", 1), icon("Sync", 1));
        let operations = tray_move_operations(
            &store_from_text(""),
            (TrayPlace::Bar, &[chat.clone(), sync.clone()], 0),
            &[],
            &mut Counting(0),
            &[],
        );
        assert_eq!(operations.len(), 1, "only the moved icon, placed first");
        assert_eq!(placed("", &operations, &[chat, sync]), [Some((TrayPlace::Bar, Some(1))), None]);
    }

    #[test]
    fn a_drop_after_unrecorded_icons_records_them_so_it_lands_where_it_was_dropped() {
        let (a, b, moved) = (icon("A", 1), icon("B", 1), icon("Moved", 1));
        let operations =
            tray_move_operations(&store_from_text(""), (TrayPlace::Bar, &[a.clone(), b.clone(), moved.clone()], 2), &[], &mut Counting(0), &[]);
        let bar = |order: u32| Some((TrayPlace::Bar, Some(order)));
        assert_eq!(placed("", &operations, &[a, b, moved]), [bar(1), bar(2), bar(3)]);
    }

    #[test]
    fn a_move_out_of_a_place_renumbers_what_it_left_and_reorders_what_it_joined() {
        let text = "[tray_icon.a]\napp = path:C:\\Apps\\A.exe\nuid = 1\nplace = bar\norder = 1\n\n\
                    [tray_icon.b]\napp = path:C:\\Apps\\B.exe\nuid = 1\nplace = bar\norder = 2\n\n\
                    [tray_icon.c]\napp = path:C:\\Apps\\C.exe\nuid = 1\nplace = bar\norder = 3\n\n\
                    [tray_icon.h]\napp = path:C:\\Apps\\H.exe\nuid = 1\nplace = hidden\norder = 1\n";
        let (a, b, c, h) = (icon("A", 1), icon("B", 1), icon("C", 1), icon("H", 1));
        let operations = tray_move_operations(
            &store_from_text(text),
            (TrayPlace::Hidden, &[b.clone(), h.clone()], 0),
            &[a.clone(), c.clone()],
            &mut Counting(0),
            &[],
        );
        let after = placed(text, &operations, &[a, b, c, h]);
        assert_eq!(
            after,
            [
                Some((TrayPlace::Bar, Some(1))),
                Some((TrayPlace::Hidden, Some(1))),
                Some((TrayPlace::Bar, Some(2))),
                Some((TrayPlace::Hidden, Some(2))),
            ]
        );
    }

    #[test]
    fn a_guid_icon_is_written_by_its_guid_and_an_unknown_program_gets_no_record() {
        let guid = TrayIdentity { slot: TraySlot::Guid(0x80 << 120), app: None };
        let unknown = TrayIdentity { slot: TraySlot::Uid(4), app: None };
        let operations =
            tray_move_operations(&store_from_text(""), (TrayPlace::Bar, &[unknown.clone(), guid.clone()], 1), &[], &mut Counting(0), &[]);
        let (store, _) = store_from_text("").with_operations(&operations).expect("applies");
        assert_eq!(store.tray_icons().len(), 1);
        assert!(store.line_texts().iter().any(|line| line == "guid = {00000000-0000-0000-0000-000000000080}"));
        assert!(tray_record_for(store.tray_icons(), &unknown).is_none());
    }

    #[test]
    fn the_default_removes_the_icon_s_record_alone_and_undo_brings_it_back() {
        use crate::config::settings::{History, Step, StepDirection, plan_step};
        let text = "[tray_icon.v]\nguid = {7820AE73-23E3-4229-82C1-E41CB67D5B9C}\nplace = bar\norder = 1\n\n\
                    [tray_icon.c]\napp = path:C:\\Apps\\Chat.exe\nuid = 1\nplace = bar\norder = 2\n";
        let guid = crate::config::tray::parse_guid("{7820AE73-23E3-4229-82C1-E41CB67D5B9C}").expect("a guid");
        let volume = TrayIdentity { slot: TraySlot::Guid(guid), app: None };
        let start = store_from_text(text);
        let operations = super::tray_default_operations(&start, &volume);
        assert_eq!(operations.len(), 1, "its record alone");
        let (cleared, changes) = start.with_operations(&operations).expect("applies");
        assert!(tray_record_for(cleared.tray_icons(), &volume).is_none(), "back to the default");
        assert!(tray_record_for(cleared.tray_icons(), &icon("Chat", 1)).is_some(), "another icon's record stays");
        let mut history = History::new();
        history.record(Step { label: "default".to_owned(), changes });
        let step = history.take_undo().expect("one step");
        let plan = plan_step(&step, &cleared, StepDirection::Undo);
        let (undone, _) = cleared.with_operations(&plan.operations).expect("undoes");
        let placed = |store: &crate::config::settings::SettingsStore| {
            tray_record_for(store.tray_icons(), &volume).map(|record| (record.id.clone(), record.place, record.order))
        };
        assert_eq!(placed(&undone), placed(&start), "Undo puts its place and order back");
        assert_eq!(undone.tray_icons().len(), start.tray_icons().len());
        assert!(super::tray_default_operations(&cleared, &volume).is_empty(), "nothing left to remove");
    }

    #[test]
    fn no_record_is_born_past_the_cap() {
        let mut text = String::new();
        for index in 0..256 {
            text.push_str(&format!("[tray_icon.r{index}]\napp = path:C:\\Apps\\R{index}.exe\nuid = 1\nplace = hidden\n\n"));
        }
        let fresh = icon("Fresh", 1);
        let operations = tray_move_operations(&store_from_text(&text), (TrayPlace::Bar, &[fresh], 0), &[], &mut Counting(0), &[]);
        assert!(operations.is_empty());
    }
}
