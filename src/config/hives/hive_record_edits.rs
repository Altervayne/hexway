//! Hive edits that capture nothing: taking a member out, a hive's name,
//! colour, mode and lead, a member's name, and deleting a hive. None touches a window; deleting
//! leaves its windows exactly where they are.

// -- Crate Imports --
use super::hive::HiveRecord;
use super::hive_keys::HiveMode;
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::StepRun;

/// The operations that take `member` out of `hive`: its record, its places in
/// every arrangement, and `lead` when it named it. No window is touched.
pub fn remove_from_hive(hive: &HiveRecord, member: &str) -> Vec<StoreOperation> {
    let mut operations = vec![StoreOperation::RemoveRecord {
        section: format!("hive_member.{}.{member}", hive.id),
    }];
    for arrangement in &hive.arrangements {
        for field in ["screen", "rect", "state", "rank"] {
            operations.push(StoreOperation::RemoveKey {
                section: arrangement.record_name(&hive.id),
                key: format!("member.{member}.{field}"),
            });
        }
    }
    if hive.lead.as_deref() == Some(member) {
        operations.push(StoreOperation::RemoveKey {
            section: hive.record_name(),
            key: "lead".to_owned(),
        });
    }
    operations
}

/// The operations that give `hive` this name and colour, and this mode when
/// one is given: without one, its mode is left as it is.
pub fn set_hive_look(
    hive: &HiveRecord,
    name: &str,
    color: Option<&str>,
    mode: Option<HiveMode>,
) -> Vec<StoreOperation> {
    let section = hive.record_name();
    let mut operations = vec![StoreOperation::SetKey {
        section: section.clone(),
        key: "name".to_owned(),
        value: name.trim().to_owned(),
    }];
    operations.push(match color {
        Some(color) => StoreOperation::SetKey {
            section: section.clone(),
            key: "color".to_owned(),
            value: color.to_owned(),
        },
        None => StoreOperation::RemoveKey {
            section: section.clone(),
            key: "color".to_owned(),
        },
    });
    if let Some(mode) = mode {
        operations.push(StoreOperation::SetKey {
            section,
            key: "mode".to_owned(),
            value: mode.token().to_owned(),
        });
    }
    operations
}

/// The operation that gives `member` of `hive` the name `name`, trimmed at
/// its ends; an empty one, or spaces only, takes its name away.
pub fn set_member_name(hive: &HiveRecord, member: &str, name: &str) -> Vec<StoreOperation> {
    let section = format!("hive_member.{}.{member}", hive.id);
    let key = "name".to_owned();
    match name.trim() {
        "" => vec![StoreOperation::RemoveKey { section, key }],
        name => vec![StoreOperation::SetKey { section, key, value: name.to_owned() }],
    }
}

/// The operation that makes `member` the member of `hive` that comes to the
/// front first.
pub fn set_hive_lead(hive: &HiveRecord, member: &str) -> Vec<StoreOperation> {
    vec![StoreOperation::SetKey {
        section: hive.record_name(),
        key: "lead".to_owned(),
        value: member.to_owned(),
    }]
}

/// The operation that gives `hive` its own mode, or takes its mode out so
/// it follows the default.
pub fn set_hive_mode(hive: &HiveRecord, mode: Option<HiveMode>) -> Vec<StoreOperation> {
    let section = hive.record_name();
    let key = "mode".to_owned();
    vec![match mode {
        Some(mode) => StoreOperation::SetKey {
            section,
            key,
            value: mode.token().to_owned(),
        },
        None => StoreOperation::RemoveKey { section, key },
    }]
}

/// The operations that make the routine with id `routine` reopen `hive`'s
/// closed windows, or none: whether a click reopens them follows it, as
/// `reopen` left unwritten says.
pub fn set_hive_rebuild(hive: &HiveRecord, routine: Option<&str>) -> Vec<StoreOperation> {
    let section = hive.record_name();
    let mut operations = vec![match routine {
        Some(routine) => StoreOperation::SetKey {
            section: section.clone(),
            key: "rebuild".to_owned(),
            value: format!("routine.{routine}"),
        },
        None => StoreOperation::RemoveKey {
            section: section.clone(),
            key: "rebuild".to_owned(),
        },
    }];
    if hive.reopen.is_some() {
        operations.push(StoreOperation::RemoveKey {
            section,
            key: "reopen".to_owned(),
        });
    }
    operations
}

/// Why a hive cannot be deleted: a routine step brings it forward, by the
/// routine's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedByRoutine(pub String);

/// The operations that delete `hive`: its record and every member and
/// arrangement record of it, of any health. Refused while a routine step
/// brings it forward. No window is touched.
pub fn delete_hive(
    store: &SettingsStore,
    hive: &str,
) -> Result<Vec<StoreOperation>, UsedByRoutine> {
    if let Some(routine) = store.start().routines().iter().find(|routine| {
        routine
            .steps
            .iter()
            .any(|step| matches!(&step.run, StepRun::Hive(id) if id == hive))
    }) {
        return Err(UsedByRoutine(routine.name.clone()));
    }
    let children = [
        format!("hive_member.{hive}."),
        format!("hive_arrangement.{hive}."),
    ];
    let mut operations: Vec<StoreOperation> = store
        .start()
        .span_names()
        .iter()
        .filter(|name| {
            let lower = name.to_ascii_lowercase();
            children.iter().any(|prefix| lower.starts_with(prefix))
        })
        .map(|name| StoreOperation::RemoveRecord {
            section: name.clone(),
        })
        .collect();
    operations.push(StoreOperation::RemoveRecord {
        section: format!("hive.{hive}"),
    });
    Ok(operations)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::set_member_name;
    use crate::config::settings::StoreOperation;
    use crate::config::store_from_text;

    #[test]
    fn a_member_s_name_is_trimmed_at_its_ends_and_an_empty_one_takes_it_away() {
        let store = store_from_text("[hive.h]\n[hive_member.h.m]\nmatch_process = wt.exe\n");
        let hive = &store.hives()[0];
        let section = "hive_member.h.m".to_owned();
        let key = "name".to_owned();
        let named = set_member_name(hive, "m", "  Deep  work ");
        let value = "Deep  work".to_owned();
        assert_eq!(named, [StoreOperation::SetKey { section: section.clone(), key: key.clone(), value }]);
        assert_eq!(set_member_name(hive, "m", "   "), [StoreOperation::RemoveKey { section, key }]);
        let read = store_from_text("[hive.h]\n[hive_member.h.m]\nname =  Deep  work \nmatch_process = wt.exe\n");
        assert_eq!(read.hives()[0].members[0].name.as_deref(), Some("Deep  work"), "the inside kept as typed");
    }
}
