//! The typed view of `settings.ini`: its singletons read through the shared
//! key tables, with every section and key it does not know reported. Records
//! are read by their own classes' readers; the view leaves them alone.

// -- Crate Imports --
use super::section_class::{SettingsSection, classify_settings_section};
use super::store::StoreSource;
use crate::config::account::{SECTION_ACCOUNT, read_account_section};
use crate::config::diagnostic::{Diagnostic, DiagnosticKind, sets_section_aside};
use crate::config::hives::read_hives_section;
use crate::config::status::{
    read_calendar_section, read_media_section, read_personality_section, read_quick_settings_section,
    read_quiet_section,
};
use crate::config::ini::IniDocument;
use crate::config::look::{
    LayerSource, LookLayer, read_clock_section, read_colors_section, read_dock_section, read_look_section,
    read_monitoring_section, read_region_section, read_start_section,
};
use crate::config::screens::read_screens_section;
use crate::config::values::report_unknown_keys;
use crate::config::windows::read_window_list_section;

/// The one key `[hexway]` knows.
pub(super) const KEY_SCHEMA: &str = "schema";

/// Read the typed view: the `[look]` and `[colors]` singletons through the
/// shared key table, reporting every section and key it does not know. What
/// the account section says is not known when the file failed to load or the
/// section was set aside.
pub(super) fn read_view(document: &IniDocument, source: StoreSource, diagnostics: &mut Vec<Diagnostic>) -> LookLayer {
    let mut look = LookLayer::default();
    look.account.faulted =
        source == StoreSource::FailedToLoad || sets_section_aside(diagnostics, SECTION_ACCOUNT);
    for section in document.sections() {
        match classify_settings_section(&section.name) {
            SettingsSection::Hexway => report_unknown_keys(section, &[KEY_SCHEMA], diagnostics),
            SettingsSection::Look => {
                read_look_section(section, LayerSource::SettingsFile, &mut look, diagnostics);
            }
            SettingsSection::Colors => {
                read_colors_section(section, LayerSource::SettingsFile, &mut look, diagnostics);
            }
            SettingsSection::Start => {
                read_start_section(section, LayerSource::SettingsFile, &mut look, diagnostics);
            }
            SettingsSection::WindowList => read_window_list_section(
                section,
                LayerSource::SettingsFile,
                &mut look.window_list,
                diagnostics,
            ),
            SettingsSection::Hives => read_hives_section(
                section,
                LayerSource::SettingsFile,
                &mut look.hives,
                diagnostics,
            ),
            SettingsSection::Calendar => read_calendar_section(
                section,
                LayerSource::SettingsFile,
                &mut look.calendar,
                diagnostics,
            ),
            SettingsSection::QuickSettings => read_quick_settings_section(
                section,
                LayerSource::SettingsFile,
                &mut look.quick_settings,
                diagnostics,
            ),
            SettingsSection::Media => {
                read_media_section(section, LayerSource::SettingsFile, &mut look.media, diagnostics);
            }
            SettingsSection::Personality => {
                read_personality_section(section, LayerSource::SettingsFile, &mut look.personality, diagnostics);
            }
            SettingsSection::Quiet => {
                read_quiet_section(section, LayerSource::SettingsFile, &mut look.quiet, diagnostics);
            }
            SettingsSection::Tray => {
                crate::config::tray::read_tray_section(section, LayerSource::SettingsFile, &mut look.tray, diagnostics);
            }
            SettingsSection::History => crate::config::history_hotkey::read_history_section(
                section,
                LayerSource::SettingsFile,
                &mut look.history,
                diagnostics,
            ),
            SettingsSection::Updates => {
                crate::config::update::read_updates_section(section, LayerSource::SettingsFile, &mut look.updates, diagnostics);
            }
            SettingsSection::Account => read_account_section(section, &mut look.account, diagnostics),
            SettingsSection::Keys => {
                crate::config::keys::read_keys_section(section, LayerSource::SettingsFile, &mut look.keys, diagnostics);
            }
            SettingsSection::Dock => read_dock_section(section, LayerSource::SettingsFile, &mut look, diagnostics),
            SettingsSection::QuickRing => crate::config::ring::read_ring_section(
                section,
                LayerSource::SettingsFile,
                &mut look.ring,
                diagnostics,
            ),
            SettingsSection::Clock => {
                read_clock_section(section, LayerSource::SettingsFile, &mut look, diagnostics);
            }
            SettingsSection::Region => {
                read_region_section(section, LayerSource::SettingsFile, &mut look, diagnostics);
            }
            SettingsSection::Screens => {
                read_screens_section(section, LayerSource::SettingsFile, &mut look, diagnostics);
            }
            SettingsSection::Monitoring => {
                read_monitoring_section(section, LayerSource::SettingsFile, &mut look, diagnostics);
            }
            SettingsSection::Record => {}
            SettingsSection::Unknown => diagnostics.push(Diagnostic::new(
                section.line_number,
                DiagnosticKind::UnknownSection {
                    name: section.name.clone(),
                },
            )),
        }
    }
    look
}
