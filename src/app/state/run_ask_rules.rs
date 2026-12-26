//! What decides an ask, apart from any window: the records a run needs
//! trusted that are not (the path of a tile, a bar pin or a quick ring item
//! is checked on the record it comes from and on what it would actually
//! open), whether an answer found what runs changed meanwhile, and the ask
//! itself.

// -- Crate Imports --
use crate::config::{
    SettingsStore, TileTarget, is_shelf_record, runs_elevated, untrusted_pin, untrusted_records, untrusted_ring_pick,
    untrusted_shelf_file, untrusted_tile,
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
    store: &SettingsStore,
    run: &StartRun,
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Vec<(String, String)> {
    match run {
        StartRun::Command { target, .. } => untrusted_records(store.start(), target, None, trusted),
        StartRun::Open { target, record, .. } | StartRun::OpenElevated { target, record, .. }
            if matches!(target, TileTarget::Path(_) | TileTarget::Url(_)) || is_elevated_action(run) =>
        {
            match record {
                Some(record) => match record.split_once('.') {
                    Some(("pin", id)) => untrusted_pin(store.pins(), id, target, trusted),
                    _ if is_shelf_record(record) => untrusted_shelf_file(record, target, trusted),
                    Some(("ring_item" | "ring_inner", _)) => untrusted_ring_pick(store.ring(), record, target, trusted),
                    _ => untrusted_tile(store.start(), record, target, trusted),
                }
                .into_iter()
                .collect(),
                None => vec![(String::new(), String::new())],
            }
        }
        _ => Vec::new(),
    }
}

/// Whether `run` is an imported quick ring item's action that opens something
/// as administrator, the one action that asks.
pub(super) fn is_elevated_action(run: &StartRun) -> bool {
    matches!(run, StartRun::OpenElevated { target, .. } if runs_elevated(target))
}

/// A pin that needs no ask runs with Start left shut; one that asks opens it.
#[cfg(test)]
mod tests {
    use super::{ask_of, untrusted_of};
    use crate::config::{TileTarget, store_from_text};
    use crate::locale::Catalog;
    use crate::ui::StartRun;

    /// The pin `pin.x`'s run, plain and as administrator.
    fn pin_runs() -> [StartRun; 2] {
        let target = TileTarget::Path("C:\\Windows\\System32\\winver.exe".to_owned());
        let (label, record) = ("winver".to_owned(), Some("pin.x".to_owned()));
        [
            StartRun::Open { target: target.clone(), label: label.clone(), record: record.clone() },
            StartRun::OpenElevated { target, label, record },
        ]
    }

    #[test]
    fn a_trusted_pin_needs_no_ask_so_start_stays_shut() {
        let store = store_from_text("[pin.x]\ntarget = path:C:\\Windows\\System32\\winver.exe\n");
        for run in pin_runs() {
            let new = untrusted_of(&store, &run, &|_, _| false);
            assert_eq!(new.len(), 1, "a new pin asks");
            let fingerprint = new[0].1.clone();
            let trusted = |name: &str, seen: &str| name == "pin.x" && seen == fingerprint;
            let untrusted = untrusted_of(&store, &run, &trusted);
            assert!(untrusted.is_empty());
            assert!(ask_of(&run, "winver", Vec::new(), false, untrusted, Catalog::english()).is_none());
        }
    }

    #[test]
    fn a_program_on_the_shelf_asks_until_it_is_trusted_and_a_document_or_a_folder_never_does() {
        let store = store_from_text("");
        let run = |path: &str| StartRun::Open {
            target: TileTarget::Path(path.to_owned()),
            label: "x".to_owned(),
            record: Some(crate::config::shelf_record(std::path::Path::new(path), false)),
        };
        for path in ["C:\\a\\Plan.pdf", "C:\\a", "C:\\a\\notes.txt"] {
            assert!(untrusted_of(&store, &run(path), &|_, _| false).is_empty(), "{path}");
        }
        for path in ["C:\\a\\setup.exe", "C:\\a\\Plan.pdf.lnk", "C:\\a\\go.PS1"] {
            let asked = untrusted_of(&store, &run(path), &|_, _| false);
            assert!(ask_of(&run(path), "x", Vec::new(), false, asked.clone(), Catalog::english()).is_some_and(|ask| ask.offers_trust), "{path}");
            let trusts = |name: &str, seen: &str| (name, seen) == (asked[0].0.as_str(), asked[0].1.as_str());
            assert!(untrusted_of(&store, &run(path), &trusts).is_empty(), "{path}: once is enough");
            assert_eq!(untrusted_of(&store, &run("C:\\b\\other.exe"), &trusts).len(), 1, "and only for that one");
        }
    }

    #[test]
    fn an_untrusted_pin_asks_so_start_opens_for_it() {
        let store = store_from_text("[pin.x]\ntarget = path:C:\\Windows\\System32\\winver.exe\n");
        for run in pin_runs() {
            let untrusted = untrusted_of(&store, &run, &|_, _| false);
            let ask = ask_of(&run, "winver", Vec::new(), false, untrusted, Catalog::english());
            assert!(ask.expect("an untrusted pin asks").offers_trust);
        }
    }
}
