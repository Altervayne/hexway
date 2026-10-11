//! Hive edits that capture where windows stand: making a hive from windows,
//! adding a member, and saving where the open members stand. Each writes
//! into the arrangement for the screens connected now, making it when the
//! hive has none for them, and refusing while an arrangement record of the
//! hive cannot be read. Nothing here touches a window or trust.

// -- Crate Imports --
use super::capture::{CapturedPlace, CapturedWindow, member_lines, placement_entries};
use super::hive::HiveRecord;
use super::screen_capture::{SeenScreen, record_screens};
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::{IdDrawer, IdSource};

// #########
// # Edits #
// #########

/// What a capture starts from: the store, the screens connected now, when it
/// happened, and where new ids come from.
pub struct CaptureContext<'capture> {
    pub store: &'capture SettingsStore,
    pub screens: &'capture [SeenScreen],
    /// `YYYY-MM-DDTHH:MM:SSZ`.
    pub saved: String,
    pub source: &'capture mut dyn IdSource,
    /// Ids an undo history still holds.
    pub held_ids: &'capture [String],
}

/// Why a capture did not write the hive's arrangement: an arrangement
/// record of it cannot be read, at `line`, and may be the one for these
/// screens. A second written beside it would leave the reader to pick one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangementUnreadable {
    /// The hive's own name, if it has one.
    pub hive: Option<String>,
    pub line: usize,
}

/// A hive about to be made.
pub struct NewHive {
    pub name: String,
    pub color: Option<String>,
    /// Its windows, front first: the front one ranks 1.
    pub windows: Vec<CapturedWindow>,
    /// The window that comes to the front, by index.
    pub lead: usize,
}

/// The operations that make `hive` from what it captured, and its id.
pub fn create_hive(context: CaptureContext<'_>, hive: &NewHive) -> (String, Vec<StoreOperation>) {
    let store = context.store;
    let mut drawer = IdDrawer::new(context.source, store.start().span_names(), context.held_ids);
    let mut operations = Vec::new();
    let screens = record_screens(context.screens, &mut drawer, &mut operations);
    let id = drawer.draw();
    let members: Vec<String> = hive.windows.iter().map(|_| drawer.draw()).collect();
    let mut lines = vec![
        format!("[hive.{id}]"),
        format!("name = {}", hive.name.trim()),
        format!("order = {}", store.hives().len() + 1),
    ];
    if let Some(color) = &hive.color {
        lines.push(format!("color = {color}"));
    }
    if let Some(lead) = members.get(hive.lead) {
        lines.push(format!("lead = {lead}"));
    }
    operations.push(StoreOperation::InsertRecord {
        section: format!("hive.{id}"),
        lines,
        after: None,
    });
    let mut arrangement = Vec::new();
    for (index, (window, member)) in hive.windows.iter().zip(&members).enumerate() {
        let alone = hive
            .windows
            .iter()
            .filter(|other| same_app(other, window))
            .count()
            == 1;
        let mut member_record = vec![format!("[hive_member.{id}.{member}]")];
        member_record.extend(member_lines(window, index + 1, alone));
        operations.push(StoreOperation::InsertRecord {
            section: format!("hive_member.{id}.{member}"),
            lines: member_record,
            after: None,
        });
        arrangement.extend(placement_entries(
            member,
            screen_of(&window.place, &screens),
            &window.place,
            index + 1,
        ));
    }
    let arrangement_id = drawer.draw();
    operations.push(new_arrangement(
        &id,
        &arrangement_id,
        &screens,
        &context.saved,
        arrangement,
    ));
    (id, operations)
}

/// The operations that add `window` to the hive `hive`, placed where it is
/// now in this screen setup's arrangement, ranked behind the others.
#[cfg(test)]
pub fn add_to_hive(
    context: CaptureContext<'_>,
    hive: &HiveRecord,
    window: &CapturedWindow,
) -> Result<Vec<StoreOperation>, ArrangementUnreadable> {
    add_all_to_hive(context, hive, std::slice::from_ref(window))
}

/// The operations that add every one of `windows` to the hive `hive`, in
/// order, each placed where it is now and ranked behind the ones before it.
pub fn add_all_to_hive(
    context: CaptureContext<'_>,
    hive: &HiveRecord,
    windows: &[CapturedWindow],
) -> Result<Vec<StoreOperation>, ArrangementUnreadable> {
    let store = context.store;
    let mut drawer = IdDrawer::new(context.source, store.start().span_names(), context.held_ids);
    let mut operations = Vec::new();
    let screens = record_screens(context.screens, &mut drawer, &mut operations);
    let mut entries = Vec::new();
    for (index, window) in windows.iter().enumerate() {
        let member = drawer.draw();
        let same_process = |process: &str| process.eq_ignore_ascii_case(&window.process_name);
        let alone = !hive.members.iter().any(|known| {
            known
                .matcher
                .as_ref()
                .is_some_and(|matcher| matcher.process.as_deref().is_some_and(same_process))
        }) && !windows.iter().enumerate().any(|(other, seen)| other != index && same_process(&seen.process_name));
        let rank = hive.members.len() + 1 + index;
        let mut record = vec![format!("[hive_member.{}.{member}]", hive.id)];
        record.extend(member_lines(window, rank, alone));
        operations.push(StoreOperation::InsertRecord {
            section: format!("hive_member.{}.{member}", hive.id),
            lines: record,
            after: None,
        });
        entries.extend(placement_entries(&member, screen_of(&window.place, &screens), &window.place, rank));
    }
    write_arrangement(
        &mut operations,
        hive,
        &screens,
        &context.saved,
        entries,
        &mut drawer,
    )?;
    Ok(operations)
}

/// The operations that save where the hive's open members stand now, each
/// with its member id, its place and its rank. Closed members keep their
/// last place.
pub fn save_arrangement(
    context: CaptureContext<'_>,
    hive: &HiveRecord,
    open: &[(String, CapturedPlace, usize)],
) -> Result<Vec<StoreOperation>, ArrangementUnreadable> {
    let store = context.store;
    let mut drawer = IdDrawer::new(context.source, store.start().span_names(), context.held_ids);
    let mut operations = Vec::new();
    let screens = record_screens(context.screens, &mut drawer, &mut operations);
    let entries = open
        .iter()
        .flat_map(|(member, place, rank)| {
            placement_entries(member, screen_of(place, &screens), place, *rank)
        })
        .collect();
    write_arrangement(
        &mut operations,
        hive,
        &screens,
        &context.saved,
        entries,
        &mut drawer,
    )?;
    Ok(operations)
}

// ###########
// # Helpers #
// ###########

/// Whether two captured windows are of one app.
fn same_app(first: &CapturedWindow, second: &CapturedWindow) -> bool {
    match (&first.app_user_model_id, &second.app_user_model_id) {
        (Some(first), Some(second)) => first.eq_ignore_ascii_case(second),
        (None, None) => first
            .process_name
            .eq_ignore_ascii_case(&second.process_name),
        _ => false,
    }
}

/// The setup a capture writes: the connected screens' records, sorted.
fn setup_of(screens: &[String]) -> Vec<String> {
    let mut setup = screens.to_vec();
    setup.sort();
    setup.dedup();
    setup
}

/// A new arrangement record holding `entries`.
fn new_arrangement(
    hive: &str,
    id: &str,
    screens: &[String],
    saved: &str,
    entries: Vec<(String, String)>,
) -> StoreOperation {
    let setup: Vec<String> = setup_of(screens)
        .iter()
        .map(|screen| format!("screen.{screen}"))
        .collect();
    let mut lines = vec![
        format!("[hive_arrangement.{hive}.{id}]"),
        format!("setup = {}", setup.join(", ")),
        format!("saved = {saved}"),
    ];
    lines.extend(
        entries
            .into_iter()
            .map(|(key, value)| format!("{key} = {value}")),
    );
    StoreOperation::InsertRecord {
        section: format!("hive_arrangement.{hive}.{id}"),
        lines,
        after: None,
    }
}

/// Write `entries` into the hive's arrangement for these screens, making one
/// when it has none: refused while an arrangement record of the hive cannot
/// be read, since it may be the one for these screens.
fn write_arrangement(
    operations: &mut Vec<StoreOperation>,
    hive: &HiveRecord,
    screens: &[String],
    saved: &str,
    entries: Vec<(String, String)>,
    drawer: &mut IdDrawer<'_>,
) -> Result<(), ArrangementUnreadable> {
    let setup = setup_of(screens);
    let existing = hive
        .arrangements
        .iter()
        .find(|arrangement| arrangement.usable && arrangement.setup == setup);
    match existing {
        Some(arrangement) => {
            let section = arrangement.record_name(&hive.id);
            for (key, value) in entries {
                operations.push(StoreOperation::SetKey {
                    section: section.clone(),
                    key,
                    value,
                });
            }
            operations.push(StoreOperation::SetKey {
                section,
                key: "saved".to_owned(),
                value: saved.to_owned(),
            });
        }
        None => {
            if let Some(&line) = hive.unreadable_arrangements.first() {
                return Err(ArrangementUnreadable {
                    hive: hive.name.clone(),
                    line,
                });
            }
            let id = drawer.draw();
            operations.push(new_arrangement(&hive.id, &id, screens, saved, entries));
        }
    }
    Ok(())
}

/// The record id of the screen `place` stands on.
fn screen_of<'screens>(place: &CapturedPlace, screens: &'screens [String]) -> &'screens str {
    screens.get(place.screen).map_or("", String::as_str)
}
