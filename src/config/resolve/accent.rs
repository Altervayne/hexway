//! The accent: the first that passes the renderer's guard, from `config.ini`,
//! then `settings.ini`, then the preset, with a line for each custom one the
//! guard refused, worded for its file. Curated accents always pass.

// -- Crate Imports --
use super::AccentGuard;
use crate::config::diagnostic::{AccentRefusal, Diagnostic, DiagnosticKind, FilePolicy, report_lines};
use crate::config::look::{AccentSeed, AccentSetting, SECTION_COLORS, SettingKey};

/// The first accent that passes the guard, from `config.ini`, then
/// `settings.ini`, then the preset, with a report for each custom one refused.
/// Curated accents always pass.
pub(super) fn resolve_accent(
    config_accent: Option<AccentSetting>,
    settings_accent: Option<AccentSetting>,
    preset_accent: AccentSeed,
    accent_guard: AccentGuard,
) -> (AccentSeed, Vec<String>) {
    let mut refused: Vec<(FilePolicy, AccentSetting, AccentRefusal)> = Vec::new();
    let mut chosen = preset_accent;
    for (policy, setting) in [
        (FilePolicy::ConfigFile, config_accent),
        (FilePolicy::SettingsFile, settings_accent),
    ] {
        let Some(setting) = setting else {
            continue;
        };
        let verdict = match setting.seed {
            AccentSeed::Curated(_) => Ok(()),
            AccentSeed::Custom { red, green, blue } => accent_guard(red, green, blue),
        };
        match verdict {
            Ok(()) => {
                chosen = setting.seed;
                break;
            }
            Err(reason) => refused.push((policy, setting, reason)),
        }
    }

    let used = chosen.canonical_text();
    let reports = refused
        .into_iter()
        .flat_map(|(policy, setting, reason)| {
            let diagnostic = Diagnostic::new(
                setting.line_number,
                DiagnosticKind::AccentRefused {
                    section: SECTION_COLORS.to_owned(),
                    key: SettingKey::Accent.name().to_owned(),
                    value: setting.seed.canonical_text(),
                    reason,
                    used: used.clone(),
                },
            );
            let file_name = match policy {
                FilePolicy::ConfigFile => "config.ini",
                FilePolicy::SettingsFile => "settings.ini",
            };
            report_lines(file_name, policy, vec![diagnostic])
        })
        .collect();
    (chosen, reports)
}
