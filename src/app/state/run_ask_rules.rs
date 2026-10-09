//! What decides an ask, apart from any window: the records a run needs
//! trusted that are not (a tile's or a bar pin's path is checked on the record
//! it comes from and on what it would actually open), whether an answer found
//! what runs changed meanwhile, and the ask itself.

// -- Crate Imports --
use crate::config::{
    PinRecord, StartRecords, TileTarget, untrusted_pin, untrusted_records, untrusted_tile,
};
use crate::locale::{Catalog, TemplateKey, TextKey};
use crate::ui::{AskLine, RunAsk, StartRun};

/// The ask's title. {name}: the command's, the routine's or the tile's name.
pub(super) const TITLE: TemplateKey<1> = TemplateKey::new("trust.title", ["name"]);
const INTRO: TextKey = TextKey::new("trust.intro");
const INTRO_NEW: TextKey = TextKey::new("trust.intro_new");

/// The ask for `run`, named `name`, doing `lines`, given what it needs
/// trusted that is not: none when nothing is untrusted and nothing asks
/// anyway. Trust is offered only when every entry names a record and a
/// fingerprint; otherwise it can only be run once.
pub(super) fn ask_of(
    run: &StartRun,
    name: &str,
    lines: Vec<AskLine>,
    asks_anyway: bool,
    untrusted: Vec<(String, String)>,
    catalog: &Catalog,
) -> Option<RunAsk> {
    if untrusted.is_empty() && !asks_anyway {
        return None;
    }
    let intro = catalog.text(if untrusted.is_empty() {
        INTRO
    } else {
        INTRO_NEW
    });
    let trustable = untrusted
        .iter()
        .all(|(record, fingerprint)| !record.is_empty() && !fingerprint.is_empty());
    Some(RunAsk {
        title: catalog.fill(TITLE, [name]),
        name: name.to_owned(),
        intro: intro.to_owned(),
        lines,
        offers_trust: !untrusted.is_empty() && trustable,
        trust: if trustable { untrusted } else { Vec::new() },
        run: run.clone(),
    })
}

/// Whether what a run still needs trusted, once the answer trusted what it
/// was shown, holds a record that could have been trusted: what it runs
/// changed while it was asked. A path with no record to trust is never one.
pub(super) fn changed_since_asked(untrusted: &[(String, String)]) -> bool {
    untrusted
        .iter()
        .any(|(record, fingerprint)| !record.is_empty() && !fingerprint.is_empty())
}

/// The records `run` needs trusted that `trusted` does not trust at their
/// fingerprints now. An entry with no record or no fingerprint is a path
/// nothing can trust: it asks every time.
pub(super) fn untrusted_of(
    records: &StartRecords,
    pins: &[PinRecord],
    run: &StartRun,
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Vec<(String, String)> {
    match run {
        StartRun::Command { target, .. } => untrusted_records(records, target, None, trusted),
        StartRun::Open { target, record, .. } | StartRun::OpenElevated { target, record, .. }
            if matches!(target, TileTarget::Path(_) | TileTarget::Url(_)) =>
        {
            match record {
                Some(record) => match record.strip_prefix("pin.") {
                    Some(id) => untrusted_pin(pins, id, target, trusted),
                    None => untrusted_tile(records, record, target, trusted),
                }
                .into_iter()
                .collect(),
                None => vec![(String::new(), String::new())],
            }
        }
        _ => Vec::new(),
    }
}
