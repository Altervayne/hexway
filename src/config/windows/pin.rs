//! Bar pins: `[pin.<id>]` records, one ordered list of the apps and programs a
//! person keeps on the bar, separate from Start's tiles so unpinning from one
//! never unpins from the other. A pin holds an `app:` or `path:` target only,
//! with the tile's identity bundle and icon keys. Reading reports what it
//! cannot use and keeps it in the file; a second pin of the same target is
//! hidden, never deleted.

// -- Crate Imports --
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::records::{RecordClass, record_class_of};
use crate::config::start::{
    StartProblem, StartRecordSink, TileAppearance, TileTarget, is_record_id, read_order,
    report_record_keys,
};
use crate::config::trust::{canonical_text, fingerprint_of, resolved_open_text};

/// The keys a pin knows besides the shared icon keys.
pub(in crate::config) const PIN_KEYS: [&str; 5] = ["order", "target", "target_path", "label", "origin"];

// ##########
// # Record #
// ##########

/// One usable pin.
#[derive(Clone, Debug, PartialEq)]
pub struct PinRecord {
    /// The id in lower case.
    pub id: String,
    /// `TileTarget::App` or `TileTarget::Path` only.
    pub target: TileTarget,
    /// The program an `app:` pin falls back to when its app is gone.
    pub target_path: Option<String>,
    pub label: Option<String>,
    pub appearance: TileAppearance,
    /// What the pin's trust is fingerprinted on, besides what it opens.
    canonical: String,
    line_number: usize,
}

impl PinRecord {
    /// The record's section name.
    pub fn record_name(&self) -> String {
        format!("pin.{}", self.id)
    }
}

/// The pins in effective order: by `order`, ties and absent orders by file
/// position. A second pin of a target an earlier pin holds is left out.
pub(in crate::config) fn read_pins(
    document: &IniDocument,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<PinRecord> {
    let mut sink = StartRecordSink { diagnostics };
    let mut read: Vec<(Option<u32>, PinRecord)> = Vec::new();
    for section in document.sections() {
        if record_class_of(&section.name) != Some(RecordClass::Pin) {
            continue;
        }
        if let Some(pin) = read_pin(section, &mut sink) {
            read.push(pin);
        }
    }
    read.sort_by_key(|(order, _)| order.unwrap_or(u32::MAX));
    let mut pins: Vec<PinRecord> = Vec::new();
    for (_, pin) in read {
        let duplicate = pins.iter().any(|kept| {
            kept.target
                .to_text()
                .eq_ignore_ascii_case(&pin.target.to_text())
        });
        if duplicate {
            sink.diagnostics.push(Diagnostic::new(
                pin.line_number,
                DiagnosticKind::StartRecord {
                    record: pin.record_name(),
                    problem: StartProblem::DuplicatePin,
                },
            ));
        } else {
            pins.push(pin);
        }
    }
    pins
}

fn read_pin(
    section: &IniSection,
    sink: &mut StartRecordSink<'_>,
) -> Option<(Option<u32>, PinRecord)> {
    report_record_keys(section, &PIN_KEYS, sink);
    let id = section.name.split_once('.').map_or("", |(_, id)| id);
    if !is_record_id(id) {
        sink.problem(section, StartProblem::BadName);
        return None;
    }
    let Some(value) = section
        .entry("target")
        .map(|entry| entry.value.clone())
        .filter(|value| !value.is_empty())
    else {
        sink.problem(section, StartProblem::MissingKey { key: "target" });
        return None;
    };
    let target = match TileTarget::parse(&value) {
        Ok(target @ (TileTarget::App(_) | TileTarget::Path(_))) => target,
        _ => {
            sink.problem(section, StartProblem::PinTarget { value });
            return None;
        }
    };
    let non_empty = |key: &str| {
        section
            .entry(key)
            .map(|entry| entry.value.clone())
            .filter(|value| !value.is_empty())
    };
    let order = read_order(section, sink);
    Some((
        order,
        PinRecord {
            id: id.to_ascii_lowercase(),
            target_path: non_empty("target_path"),
            label: non_empty("label"),
            appearance: TileAppearance::read(section),
            canonical: canonical_text("pin", section),
            line_number: section.line_number,
            target,
        },
    ))
}

// #########
// # Trust #
// #########

/// What launching the pin `id` through `running` (its own target, or the
/// program an `app:` pin falls back to) needs trusted, when `trusted` does
/// not trust it yet: the pin, fingerprinted on what it would actually run.
/// Only a path needs trust. A pin made from Hexway's own menu is trusted as
/// it is made (`made_pin_trust`); one written by hand or imported asks on
/// its first launch. A pin the file no longer holds comes back with an empty
/// fingerprint, which nothing can trust.
pub fn untrusted_pin(
    pins: &[PinRecord],
    id: &str,
    running: &TileTarget,
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Option<(String, String)> {
    if !matches!(running, TileTarget::Path(_)) {
        return None;
    }
    let record = format!("pin.{id}");
    let Some(pin) = pins.iter().find(|pin| pin.id == id) else {
        return Some((record, String::new()));
    };
    let fingerprint = fingerprint_of(&[pin.canonical.clone(), resolved_open_text(running)]);
    (!trusted(&record, &fingerprint)).then_some((record, fingerprint))
}

/// The trust a pin made from Hexway's own menu is given as it is made: the
/// pin `id` fingerprinted on the program it may run (its path, or the program
/// an `app:` pin falls back to). An app pin with no program needs none.
pub fn made_pin_trust(pins: &[PinRecord], id: &str) -> Vec<(String, String)> {
    let Some(pin) = pins.iter().find(|pin| pin.id == id) else {
        return Vec::new();
    };
    let running = match (&pin.target, &pin.target_path) {
        (TileTarget::Path(_), _) => Some(pin.target.clone()),
        (TileTarget::App(_), Some(path)) => Some(TileTarget::Path(path.clone())),
        _ => None,
    };
    running
        .and_then(|running| untrusted_pin(pins, id, &running, &|_, _| false))
        .into_iter()
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{made_pin_trust, untrusted_pin};
    use crate::config::TileTarget;
    use crate::config::store_from_text;

    #[test]
    fn pins_read_in_order_and_keep_app_and_path_targets_only() {
        let store = store_from_text(
            "[pin.b]\norder = 2\ntarget = path:C:\\Tools\\x.exe\n\
             [pin.a]\norder = 1\ntarget = app:Microsoft.WindowsCalculator_8wekyb3d8bbwe!App\n\
             [pin.c]\norder = 3\ntarget = url:https://example.com\n\
             [pin.d]\norder = 4\n",
        );
        let ids: Vec<&str> = store.pins().iter().map(|pin| pin.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
    }

    #[test]
    fn a_second_pin_of_one_target_is_hidden_and_kept_in_the_file() {
        let text = "[pin.a]\ntarget = path:C:\\x.exe\n[pin.b]\ntarget = PATH:c:\\X.EXE\n";
        let store = store_from_text(text);
        assert_eq!(store.pins().len(), 1);
        assert!(store.line_texts().iter().any(|line| line == "[pin.b]"));
    }

    #[test]
    fn a_pin_made_from_the_menu_runs_with_no_ask_and_a_hand_written_one_still_asks() {
        let store = store_from_text(
            "[pin.m]\ntarget = path:C:\\Made\\made.exe\n[pin.h]\ntarget = path:C:\\Hand\\hand.exe\n\
             [pin.s]\ntarget = app:Valve.Steam.Client\ntarget_path = %ProgramFiles%\\Steam\\steam.exe\n",
        );
        let pins = store.pins();
        let mut trust = crate::config::TrustFile::default();
        for id in ["m", "s"] {
            for (record, fingerprint) in made_pin_trust(pins, id) {
                trust.trust(&record, &fingerprint);
            }
        }
        let trusted = |record: &str, fingerprint: &str| trust.trusts(record, fingerprint);
        let made = TileTarget::Path("C:\\Made\\made.exe".to_owned());
        assert!(untrusted_pin(pins, "m", &made, &trusted).is_none(), "made from the menu: no ask");
        let fallback = TileTarget::Path("%ProgramFiles%\\Steam\\steam.exe".to_owned());
        assert!(untrusted_pin(pins, "s", &fallback, &trusted).is_none(), "an app pin's program too");
        let hand = TileTarget::Path("C:\\Hand\\hand.exe".to_owned());
        assert!(untrusted_pin(pins, "h", &hand, &trusted).is_some(), "written by hand: it asks");
        assert!(made_pin_trust(pins, "gone").is_empty());
    }

    #[test]
    fn a_path_pin_asks_once_and_an_app_pin_never_asks() {
        let store =
            store_from_text("[pin.p]\ntarget = path:C:\\x.exe\n[pin.q]\ntarget = app:Calc!App\n");
        let pins = store.pins();
        let running = TileTarget::Path("C:\\x.exe".to_owned());
        let (record, fingerprint) =
            untrusted_pin(pins, "p", &running, &|_, _| false).expect("a path asks");
        assert_eq!(record, "pin.p");
        assert!(
            untrusted_pin(pins, "p", &running, &|name, print| {
                name == "pin.p" && print == fingerprint
            })
            .is_none()
        );
        let app = TileTarget::App("Calc!App".to_owned());
        assert!(untrusted_pin(pins, "q", &app, &|_, _| false).is_none());
    }
}
