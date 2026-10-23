//! Quick commands and routines as the editors read them: each record's keys
//! exactly as written, so an edit sets or removes one key and never rewrites
//! a line it does not own. A routine's steps come in the order they run (by
//! `order`, then by place in the file); a step whose lines cannot be read is
//! listed too, by name, so the editor shows it rather than hiding it.

// -- Crate Imports --
use crate::config::settings::SettingsStore;

/// A record's keys as written, keys in lower case, in file order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecordKeys {
    /// `command.<id>`, `routine.<id>` or `routine_step.<routine>.<id>`, in
    /// lower case.
    pub section: String,
    pub id: String,
    pub keys: Vec<(String, String)>,
}

impl RecordKeys {
    /// The value of `key`, if written and not blank.
    pub fn value(&self, key: &str) -> Option<&str> {
        self.keys
            .iter()
            .find(|(written, _)| written == key)
            .map(|(_, value)| value.as_str())
            .filter(|value| !value.is_empty())
    }

    /// The numbered arguments, in number order.
    pub fn arguments(&self) -> Vec<String> {
        let mut numbered: Vec<(u32, &str)> = self
            .keys
            .iter()
            .filter_map(|(key, value)| {
                let number = key.strip_prefix("argument.")?.parse::<u32>().ok()?;
                Some((number, value.as_str()))
            })
            .collect();
        numbered.sort_by_key(|(number, _)| *number);
        numbered
            .into_iter()
            .map(|(_, value)| value.to_owned())
            .collect()
    }

    /// The keys holding arguments, as written.
    pub fn argument_keys(&self) -> Vec<String> {
        self.keys
            .iter()
            .filter(|(key, _)| key.starts_with("argument."))
            .map(|(key, _)| key.clone())
            .collect()
    }
}

/// One step of a routine: its keys, or only its name when its lines cannot
/// be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepEntries {
    pub keys: RecordKeys,
    pub readable: bool,
}

/// A routine with its steps in run order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoutineEntries {
    pub keys: RecordKeys,
    pub steps: Vec<StepEntries>,
}

/// Every quick command and routine the file holds intact.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditorRecords {
    pub commands: Vec<RecordKeys>,
    pub routines: Vec<RoutineEntries>,
}

impl EditorRecords {
    /// The first routine with a step naming the command `section` as its
    /// target, of any kind and any case: a command it runs is not deleted.
    pub fn routine_running(&self, section: &str) -> Option<&RoutineEntries> {
        let runs_it = |target: Option<&str>| target.is_some_and(|target| target.eq_ignore_ascii_case(section));
        self.routines
            .iter()
            .find(|routine| routine.steps.iter().any(|step| runs_it(step.keys.value("target"))))
    }
}

/// Read the commands and routines of `store` as the editors show them.
pub fn editor_records(store: &SettingsStore) -> EditorRecords {
    let class_of = |name: &str| name.split('.').next().unwrap_or("").to_ascii_lowercase();
    let read = store.record_keys(&|name: &str| {
        matches!(
            class_of(name).as_str(),
            "command" | "routine" | "routine_step"
        )
    });
    let names = store.start().span_names();
    let place_of = |section: &str| {
        names
            .iter()
            .position(|name| name.eq_ignore_ascii_case(section))
            .unwrap_or(usize::MAX)
    };
    let mut records = EditorRecords::default();
    let mut steps: Vec<(String, StepEntries, usize)> = Vec::new();
    for (section, keys) in read {
        let place = place_of(&section);
        let mut parts = section.splitn(3, '.');
        let class = parts.next().unwrap_or_default().to_owned();
        let first = parts.next().unwrap_or_default().to_owned();
        let second = parts.next().map(str::to_owned);
        match (class.as_str(), second) {
            ("command", None) => records.commands.push(RecordKeys {
                section,
                id: first,
                keys,
            }),
            ("routine", None) => records.routines.push(RoutineEntries {
                keys: RecordKeys {
                    section,
                    id: first,
                    keys,
                },
                steps: Vec::new(),
            }),
            ("routine_step", Some(id)) => steps.push((
                first,
                StepEntries {
                    keys: RecordKeys { section, id, keys },
                    readable: true,
                },
                place,
            )),
            _ => {}
        }
    }
    let read_names: Vec<String> = steps
        .iter()
        .map(|(_, step, _)| step.keys.section.clone())
        .collect();
    let broken = names.iter().enumerate().filter_map(|(place, name)| {
        let lower = name.to_ascii_lowercase();
        let rest = lower.strip_prefix("routine_step.")?;
        let (routine, id) = rest.split_once('.')?;
        (!read_names.contains(&lower)).then(|| {
            let step = StepEntries {
                keys: RecordKeys {
                    section: lower.clone(),
                    id: id.to_owned(),
                    keys: Vec::new(),
                },
                readable: false,
            };
            (routine.to_owned(), step, place)
        })
    });
    let broken: Vec<_> = broken.collect();
    steps.extend(broken);
    steps.sort_by_key(|(_, step, place)| {
        let order = step
            .keys
            .value("order")
            .and_then(|order| order.parse::<u32>().ok());
        (order.is_none(), order.unwrap_or(0), *place)
    });
    for (routine, step, _) in steps {
        if let Some(entries) = records
            .routines
            .iter_mut()
            .find(|entries| entries.keys.id == routine)
        {
            entries.steps.push(step);
        }
    }
    records
}
