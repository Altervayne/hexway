//! The apps Hexboard never keeps copies from: `[exclude.<id>]` records of its
//! `settings.ini`, each a program's file name or full path, a name to show and
//! an order. The program is personal, so no report repeats it. A
//! record that does not read, repeats an earlier program or sits past the cap
//! is kept in the file, not used, and reported; records without an order
//! follow the ordered ones in file order.

// -- Crate Imports --
use crate::config::StoreOperation;
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::start::{StartProblem, StartRecordSink, is_record_id};
use crate::config::values::{non_empty_value, read_value, report_unknown_keys};
use crate::sha256::sha256_hex;

const EXCLUDE_CLASS: &str = "exclude";
const KEY_PROCESS: &str = "process";
const KEY_NAME: &str = "name";
const KEY_ORDER: &str = "order";

const EXPECTED_PROCESS: &str = "a program's file name or full path, without a wildcard";
const EXPECTED_ORDER: &str = "a whole number, 0 or more";

/// The most records used.
const MOST_EXCLUSIONS: usize = 200;
const LONGEST_PROCESS_NAME: usize = 260;
/// The longest path Windows takes.
const LONGEST_PROCESS_PATH: usize = 32767;
/// The hex digits of a made record's id.
const ID_DIGITS: usize = 8;

/// One app never kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exclusion {
    pub id: String,
    /// The program's file name or full path, as written but with backslashes,
    /// matched ignoring case.
    pub process: String,
    /// Absent when the file name is all there is to show.
    pub name: Option<String>,
}

/// Why an app is not added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionRefused {
    NotAProgramName,
    Full,
}

/// Whether a section name is shaped like an exclusion, whatever its id.
pub(in crate::config) fn is_exclusion_record(name: &str) -> bool {
    name.split_once('.').is_some_and(|(class, _)| class.eq_ignore_ascii_case(EXCLUDE_CLASS))
}

/// `value` as a program's file name or full path, or what a valid one is.
fn program_name(value: &str) -> Result<String, &'static str> {
    let value = value.replace('/', "\\");
    let unusable = |character: char| character.is_control() || r#":*?"<>|"#.contains(character);
    let (folder, name) = value.rsplit_once('\\').map_or((None, value.as_str()), |(folder, name)| (Some(folder), name));
    let named = !name.is_empty() && name.chars().count() <= LONGEST_PROCESS_NAME && !name.contains(unusable);
    // A folder starts at a drive or at a share: one relative to another
    // matches no program.
    let rooted = folder.is_none_or(|folder| {
        let below = match folder.as_bytes() {
            [drive, b':', ..] if drive.is_ascii_alphabetic() => Some(&folder[2..]).filter(|rest| rest.is_empty() || rest.starts_with('\\')),
            _ => folder.strip_prefix(r"\\"),
        };
        below.is_some_and(|below| !below.contains(unusable))
    });
    if !named || !rooted || value.chars().count() > LONGEST_PROCESS_PATH {
        return Err(EXPECTED_PROCESS);
    }
    Ok(value)
}

/// Whether `exclusions` already name `process`.
fn names(exclusions: &[Exclusion], process: &str) -> bool {
    let process = process.to_lowercase();
    exclusions.iter().any(|kept| kept.process.to_lowercase() == process)
}

// ###########
// # Reading #
// ###########

/// The usable exclusions of `document`, in order: the first for each program,
/// the first 200.
pub(in crate::config) fn read_exclusions(document: &IniDocument, diagnostics: &mut Vec<Diagnostic>) -> Vec<Exclusion> {
    let mut read: Vec<(Option<u32>, Exclusion)> = Vec::new();
    let mut kept: Vec<Exclusion> = Vec::new();
    let mut over = false;
    for section in document.sections() {
        if !is_exclusion_record(&section.name) {
            continue;
        }
        let Some((order, exclusion)) = read_record(section, diagnostics) else {
            continue;
        };
        let mut sink = StartRecordSink { diagnostics };
        if names(&kept, &exclusion.process) {
            sink.problem(section, StartProblem::DuplicateExclusion);
        } else if kept.len() >= MOST_EXCLUSIONS {
            if !std::mem::replace(&mut over, true) {
                sink.problem(section, StartProblem::ExclusionsOverCap);
            }
        } else {
            kept.push(exclusion.clone());
            read.push((order, exclusion));
        }
    }
    read.sort_by_key(|(order, _)| (order.is_none(), *order));
    read.into_iter().map(|(_, exclusion)| exclusion).collect()
}

fn read_record(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) -> Option<(Option<u32>, Exclusion)> {
    let id = section.name.split_once('.').map_or("", |(_, id)| id);
    if !is_record_id(id) {
        StartRecordSink { diagnostics }.problem(section, StartProblem::BadName);
        return None;
    }
    report_unknown_keys(section, &[KEY_PROCESS, KEY_NAME, KEY_ORDER], diagnostics);
    let Some(entry) = section.entry(KEY_PROCESS).filter(|entry| !entry.value.is_empty()) else {
        StartRecordSink { diagnostics }.problem(section, StartProblem::MissingKey { key: KEY_PROCESS });
        return None;
    };
    let process = match program_name(&entry.value) {
        Ok(process) => process,
        Err(expected) => {
            let kind = DiagnosticKind::UnusablePrivateValue {
                section: section.name.clone(),
                key: entry.key.clone(),
                expected,
                used: "no record",
            };
            diagnostics.push(Diagnostic::new(entry.line_number, kind));
            return None;
        }
    };
    let parse = |value: &str| value.parse::<u32>().map_err(|_| EXPECTED_ORDER);
    let order = read_value(section, KEY_ORDER, parse, "the file's order", diagnostics).map(|(order, _)| order);
    let exclusion = Exclusion { id: id.to_ascii_lowercase(), process, name: non_empty_value(section, KEY_NAME) };
    Some((order, exclusion))
}

// ##########
// # Adding #
// ##########

/// The operations that add `process` to `exclusions`, shown as `name`; none
/// when it is already there. Past the cap the app is refused, never another
/// one dropped.
pub fn exclusion_operations(
    exclusions: &[Exclusion],
    process: &str,
    name: Option<&str>,
) -> Result<Vec<StoreOperation>, ExclusionRefused> {
    let process = program_name(process.trim()).map_err(|_| ExclusionRefused::NotAProgramName)?;
    if names(exclusions, &process) {
        return Ok(Vec::new());
    }
    if exclusions.len() >= MOST_EXCLUSIONS {
        return Err(ExclusionRefused::Full);
    }
    let section = record_of(&process);
    let mut lines = vec![format!("[{section}]"), format!("{KEY_PROCESS} = {process}")];
    let shown: String = name.unwrap_or_default().chars().filter(|character| !character.is_control()).collect();
    if !shown.trim().is_empty() {
        lines.push(format!("{KEY_NAME} = {}", shown.trim()));
    }
    lines.push(format!("{KEY_ORDER} = {}", exclusions.len() + 1));
    Ok(vec![StoreOperation::InsertRecord { section, lines, after: None }])
}

/// The operation that lets copies from `exclusion` be kept again.
pub fn exclusion_removal(exclusion: &Exclusion) -> StoreOperation {
    StoreOperation::RemoveRecord { section: format!("{EXCLUDE_CLASS}.{}", exclusion.id) }
}

/// The record that leaves `process` out, `None` when it names no program.
pub fn exclusion_record(process: &str) -> Option<String> {
    program_name(process.trim()).ok().map(|process| record_of(&process))
}

fn record_of(process: &str) -> String {
    let id = sha256_hex(process.to_lowercase().as_bytes())[..ID_DIGITS].to_ascii_lowercase();
    format!("{EXCLUDE_CLASS}.{id}")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Exclusion, ExclusionRefused, exclusion_operations, read_exclusions};
    use crate::config::StoreOperation;
    use crate::config::decode::decode;
    use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
    use crate::config::ini::parse;
    use crate::config::start::StartProblem;

    fn read(text: &str) -> (Vec<Exclusion>, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let document = parse(&decode(text.as_bytes()).unwrap(), &mut diagnostics);
        let exclusions = read_exclusions(&document, &mut diagnostics);
        (exclusions, diagnostics)
    }

    fn problems(diagnostics: &[Diagnostic]) -> Vec<String> {
        diagnostics
            .iter()
            .map(|diagnostic| match &diagnostic.kind {
                DiagnosticKind::InvalidValue { key, .. } | DiagnosticKind::UnusablePrivateValue { key, .. } => {
                    format!("invalid {key}")
                }
                DiagnosticKind::StartRecord { problem: StartProblem::BadName, .. } => "bad name".to_owned(),
                DiagnosticKind::StartRecord { problem: StartProblem::MissingKey { key }, .. } => format!("no {key}"),
                DiagnosticKind::StartRecord { record, problem: StartProblem::DuplicateExclusion } => format!("twice {record}"),
                DiagnosticKind::StartRecord { record, problem: StartProblem::ExclusionsOverCap } => format!("over {record}"),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    fn processes(exclusions: &[Exclusion]) -> Vec<&str> {
        exclusions.iter().map(|exclusion| exclusion.process.as_str()).collect()
    }

    /// `count` records, each for its own program.
    fn many(count: usize) -> String {
        (0..count).map(|number| format!("[exclude.r{number}]\nprocess = p{number}.exe\n")).collect()
    }

    #[test]
    fn records_read_in_order_and_the_first_of_a_program_wins() {
        let (exclusions, diagnostics) = read(
            "[exclude.b]\nprocess = two.exe\norder = 2\n[exclude.c]\nprocess = loose.exe\n\
             [EXCLUDE.A]\nprocess = One.exe\nname = My password tool\norder = 1\n[exclude.d]\nprocess = ONE.EXE\n",
        );
        assert_eq!(processes(&exclusions), ["One.exe", "two.exe", "loose.exe"]);
        assert_eq!((exclusions[0].id.as_str(), exclusions[0].name.as_deref()), ("a", Some("My password tool")));
        assert_eq!(exclusions[1].name, None);
        assert_eq!(problems(&diagnostics), ["twice exclude.d"]);
    }

    #[test]
    fn a_record_without_a_usable_program_is_left_out_and_reported() {
        let long = "a".repeat(261);
        let (exclusions, diagnostics) = read(&format!(
            "[exclude.a]\nname = x\n[exclude.b]\nprocess = tools\\k.exe\n[exclude.c]\nprocess = *.exe\n\
             [exclude.d]\nprocess = {long}\n[exclude.no id]\nprocess = a.exe\n\
             [exclude.e]\nprocess = ok.exe\norder = first\n",
        ));
        assert_eq!(processes(&exclusions), ["ok.exe"]);
        assert_eq!(
            problems(&diagnostics),
            ["no process", "invalid process", "invalid process", "invalid process", "bad name", "invalid order"]
        );
    }

    #[test]
    fn a_full_path_is_kept_as_one_and_no_report_repeats_a_program() {
        let (exclusions, diagnostics) = read(
            "[exclude.a]\nprocess = C:\\Tools\\KeePass.exe\n[exclude.b]\nprocess = d:/apps/Vault.exe\n\
             [exclude.c]\nprocess = \\\\server\\share\\k.exe\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(processes(&exclusions), [r"C:\Tools\KeePass.exe", r"d:\apps\Vault.exe", r"\\server\share\k.exe"]);
        for refused in [r"Secret\k.exe", r"C:Secret.exe", r"C:\Secret\", r"C:\Secret\*.exe", r"C:\Se:cret\k.exe", r"\Secret\k.exe"] {
            let (exclusions, diagnostics) = read(&format!("[exclude.a]\nprocess = {refused}\n"));
            assert!(exclusions.is_empty(), "{refused}");
            let said: Vec<String> = diagnostics.iter().map(ToString::to_string).collect();
            assert!(said.len() == 1 && !said[0].contains("ecret") && !said[0].contains("Se:"), "{refused}: {said:?}");
        }
    }

    #[test]
    fn records_past_the_cap_are_reported_once_and_not_used() {
        let (exclusions, diagnostics) = read(&many(202));
        assert_eq!(exclusions.len(), 200);
        assert_eq!(problems(&diagnostics), ["over exclude.r200"]);
    }

    #[test]
    fn an_app_is_added_once_and_refused_past_the_cap_with_the_reason() {
        let added = exclusion_operations(&[], " Keys.exe ", Some("Keys\n")).expect("added");
        let [StoreOperation::InsertRecord { section, lines, after: None }] = &added[..] else {
            panic!("{added:?}");
        };
        assert_eq!(lines[1..], ["process = Keys.exe", "name = Keys", "order = 1"]);
        let text = lines.join("\n");
        let (exclusions, diagnostics) = read(&text);
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(format!("exclude.{}", exclusions[0].id), *section);
        assert_eq!(exclusion_operations(&exclusions, "KEYS.EXE", None), Ok(Vec::new()));
        for process in ["", r"tools\k.exe", "a|b"] {
            assert_eq!(exclusion_operations(&[], process, None), Err(ExclusionRefused::NotAProgramName), "{process:?}");
        }
        let (full, _) = read(&many(200));
        assert_eq!(exclusion_operations(&full, "new.exe", None), Err(ExclusionRefused::Full));
        assert_eq!(exclusion_operations(&full, "p0.exe", None), Ok(Vec::new()));
    }
}
