//! `[bar.<id>]` records: one screen's bar, naming the screen record it sits on
//! and the bar keys set for it. A record is written only when the person edits
//! a screen, never for a screen that merely has a bar. A bar naming no screen
//! record the file holds is not used, and of two usable bars naming one
//! screen only the first in file order is: one bar per screen. Of two bars
//! naming themselves main, the first is; the later one is reported.

// -- Crate Imports --
use super::bar_keys::{BAR_KEYS, BarFallbacks, BarKeys, BarProfile, read_bar_keys};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::{IniDocument, IniSection};
use crate::config::records::{RecordClass, record_class_of};
use crate::config::start::{StartProblem, StartRecordSink, is_record_id, report_record_keys};

pub(in crate::config) const KEY_SCREEN: &str = "screen";

/// What an invalid bar key falls back to in `settings.ini`.
const FALLBACKS: BarFallbacks = BarFallbacks {
    look: "[look]",
    scope: "[window_list] scope",
    alignment: "[window_list] alignment",
    profile: "the screen's own",
};

/// One usable bar record.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BarRecord {
    /// The id in lower case.
    pub id: String,
    /// The screen record it sits on, by id in lower case.
    pub screen: String,
    pub keys: BarKeys,
    /// Its place among the usable bar records, in file order.
    pub order: usize,
}

/// Every usable bar record, in file order. `screen_ids` are the usable screen
/// records' ids.
pub(in crate::config) fn read_bars(
    document: &IniDocument,
    screen_ids: &[String],
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<BarRecord> {
    let mut bars: Vec<BarRecord> = Vec::new();
    for section in document
        .sections()
        .iter()
        .filter(|section| record_class_of(&section.name) == Some(RecordClass::Bar))
    {
        let mut sink = StartRecordSink {
            diagnostics: &mut *diagnostics,
        };
        let Some(bar) = read_bar(section, screen_ids, &mut sink) else {
            continue;
        };
        if bars.iter().any(|earlier| earlier.screen == bar.screen) {
            sink.problem(section, StartProblem::SecondBarOnScreen);
            continue;
        }
        let main = Some(BarProfile::Main);
        if bar.keys.profile == main && bars.iter().any(|earlier| earlier.keys.profile == main) {
            sink.problem(section, StartProblem::SecondMain);
        }
        bars.push(BarRecord {
            order: bars.len(),
            ..bar
        });
    }
    bars
}

fn read_bar(
    section: &IniSection,
    screen_ids: &[String],
    sink: &mut StartRecordSink<'_>,
) -> Option<BarRecord> {
    let mut known: Vec<&str> = vec![KEY_SCREEN];
    known.extend_from_slice(BAR_KEYS);
    report_record_keys(section, &known, sink);
    let id = section.name.split_once('.').map_or("", |(_, id)| id);
    if !is_record_id(id) {
        sink.problem(section, StartProblem::BadName);
        return None;
    }
    let Some(screen) = section
        .entry(KEY_SCREEN)
        .map(|entry| entry.value.trim())
        .filter(|value| !value.is_empty())
    else {
        sink.problem(section, StartProblem::MissingKey { key: KEY_SCREEN });
        return None;
    };
    let screen_id = screen
        .split_once('.')
        .filter(|(class, id)| class.eq_ignore_ascii_case("screen") && is_record_id(id))
        .map(|(_, id)| id.to_ascii_lowercase());
    let Some(screen_id) = screen_id.filter(|id| screen_ids.contains(id)) else {
        sink.problem(
            section,
            StartProblem::Dangling {
                key: KEY_SCREEN,
                value: screen.to_owned(),
            },
        );
        return None;
    };
    Some(BarRecord {
        id: id.to_ascii_lowercase(),
        screen: screen_id,
        keys: read_bar_keys(section, &FALLBACKS, &mut *sink.diagnostics),
        order: 0,
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::DockEdge;
    use crate::config::screens::{BarModule, BarProfile, ZoneEntry};
    use crate::config::store_from_text;

    const SCREENS: &str = "[screen.aa]\nedid_product = A0B4\n[screen.bb]\nedid_product = B0B4\n";

    #[test]
    fn a_bar_reads_its_screen_and_keys() {
        let store = store_from_text(&format!(
            "{SCREENS}[bar.01]\nscreen = Screen.AA\nedge = left\nprofile = custom\n\
             start = start_button, zz_unread\nwidth = wide\n"
        ));
        let bar = &store.bars()[0];
        assert_eq!((bar.id.as_str(), bar.screen.as_str()), ("01", "aa"));
        assert_eq!(bar.keys.edge, Some(DockEdge::Left));
        assert_eq!(bar.keys.profile, Some(BarProfile::Custom));
        let zones = bar.keys.zones.clone().expect("zones");
        assert_eq!(
            zones.start,
            [
                ZoneEntry::Module(BarModule::StartButton),
                ZoneEntry::Unreadable("zz_unread".to_owned())
            ]
        );
        assert!(zones.end.is_empty());
    }

    #[test]
    fn a_bar_on_no_known_screen_or_a_second_on_one_screen_is_not_used() {
        let mut diagnostics = Vec::new();
        let text = format!(
            "{SCREENS}[bar.01]\nscreen = screen.cc\n[bar.02]\nscreen = screen.aa\nedge = top\n\
             [bar.03]\nscreen = screen.aa\n[bar.04]\nedge = top\n"
        );
        let store = crate::config::SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics)
            .expect("decodes");
        let ids: Vec<&str> = store.bars().iter().map(|bar| bar.id.as_str()).collect();
        assert_eq!(ids, ["02"]);
        assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
    }

    #[test]
    fn a_second_bar_naming_itself_main_is_reported_and_still_used() {
        let mut diagnostics = Vec::new();
        let text = format!(
            "{SCREENS}[bar.01]\nscreen = screen.aa\nprofile = main\n\
             [bar.02]\nscreen = screen.bb\nprofile = main\n"
        );
        let store = crate::config::SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics)
            .expect("decodes");
        assert_eq!(store.bars().len(), 2);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(diagnostics[0].to_string().contains("names itself main"));
    }
}
