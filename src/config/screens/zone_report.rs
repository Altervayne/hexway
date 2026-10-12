//! What a bar layer's zone lists are told about as they are read: a token
//! that names no module this build knows, and a module listed a second
//! time. A reserved name is kept quietly, for the build that reads it; every
//! token stays in the file either way.

// -- Crate Imports --
use super::bar_keys::{KEY_CENTER, KEY_END, KEY_START};
use super::bar_modules::{BarModule, BarZones, RESERVED_TOKENS, ZoneEntry};
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::IniSection;

/// Report each zone list token that names no module (a reserved name is
/// kept quietly, for the build that reads it), and each module listed a
/// second time, in reading order: start, center, end.
pub(super) fn report_zone_tokens(section: &IniSection, zones: &BarZones, diagnostics: &mut Vec<Diagnostic>) {
    let keys = [KEY_START, KEY_CENTER, KEY_END];
    let mut seen: Vec<BarModule> = Vec::new();
    for (key, (_, entries)) in keys.into_iter().zip(zones.lists()) {
        let Some(entry) = section.entry(key) else {
            continue;
        };
        for item in entries {
            let kind = match item {
                ZoneEntry::Module(module) if seen.contains(module) => DiagnosticKind::RepeatedModule {
                    section: section.name.clone(),
                    key: entry.key.clone(),
                    token: module.token().to_owned(),
                },
                ZoneEntry::Module(module) => {
                    seen.push(*module);
                    continue;
                }
                ZoneEntry::Unreadable(token)
                    if RESERVED_TOKENS.iter().any(|reserved| reserved.eq_ignore_ascii_case(token)) =>
                {
                    continue;
                }
                ZoneEntry::Unreadable(token) => DiagnosticKind::UnknownModule {
                    section: section.name.clone(),
                    key: entry.key.clone(),
                    token: token.clone(),
                },
            };
            diagnostics.push(Diagnostic::new(entry.line_number, kind));
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::diagnostic::DiagnosticKind;
    use crate::config::screens::{BarLineup, BarModule};

    #[test]
    fn unknown_and_repeated_modules_are_reported_and_reserved_names_are_not() {
        let mut diagnostics = Vec::new();
        let text = "[screen.aa]\nedid_product = A0B4\n[bar.01]\nscreen = screen.aa\nprofile = custom\n\
                    start = start_button, world_clock, clokc\ncenter = media, agenda\n\
                    end = clock, start_button, bell\n";
        let store = crate::config::SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics)
            .expect("decodes");
        let kinds: Vec<&DiagnosticKind> = diagnostics.iter().map(|diagnostic| &diagnostic.kind).collect();
        assert_eq!(kinds.len(), 2, "{kinds:?}");
        assert!(matches!(kinds[0], DiagnosticKind::UnknownModule { token, .. } if token == "clokc"));
        assert!(matches!(kinds[1], DiagnosticKind::RepeatedModule { token, .. } if token == "start_button"));
        assert_eq!(diagnostics[1].line_number, 8);
        let zones = store.bars()[0].keys.zones.clone().expect("zones");
        let lineup = BarLineup::of_zones(&zones);
        assert!(lineup.start.contains(BarModule::StartButton) && !lineup.end.contains(BarModule::StartButton));
        assert_eq!(zones.end.len(), 3, "every token stays in the file");
    }
}
