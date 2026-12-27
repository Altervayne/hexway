//! The settings window's setup actions carried out: an app, file or folder
//! put in the side panel, an editor's change, a step placed on a screen, a
//! test run, and a path picked for an editor's field.

// -- Crate Imports --
use super::super::AppState;
use super::PathUse;
use super::record_commits::MadeFor;
use crate::config::{RecordEdit, SeenScreen};
use crate::ui::SettingsAction;

impl AppState {
    /// Carry out a setup action from the settings window; others are not
    /// this file's.
    pub(in crate::app::state) fn act_on_setup_action(&mut self, action: SettingsAction) {
        if self.act_on_colour_action(&action) {
            return;
        }
        match action {
            SettingsAction::AddPathToBand(kind) => {
                self.pick_path_for(PathUse::SettingsItem, kind);
            }
            SettingsAction::Record {
                edit,
                label,
                coalesce,
                announce,
                pin_page,
                to_side,
                for_terminal,
            } => {
                let made = MadeFor { pin_page, to_side, for_terminal };
                self.commit_record((edit, label), coalesce, announce, made);
            }
            SettingsAction::WriteRoutine {
                name,
                first_step,
                pin_page,
                to_side,
            } => self.write_routine(name, first_step, MadeFor { pin_page, to_side, for_terminal: false }),
            SettingsAction::PlaceStep {
                step,
                zone,
                screen,
                label,
                coalesce,
            } => {
                let screen = screen.and_then(|index| self.settings.screens.get(index));
                let screen = screen.map(|screen| SeenScreen {
                    record: screen.record.clone(),
                    clues: screen.clues.clone(),
                    name: screen.name.clone(),
                });
                let zone = Some(zone);
                let edit = RecordEdit::PlaceStep { step, zone, screen };
                self.commit_record((edit, label), coalesce, false, MadeFor::default());
            }
            SettingsAction::TestRecord(section) => self.run_record(&section),
            SettingsAction::StartEmpty => self.start_empty(),
            SettingsAction::StartWithWindows(on) => self.set_start_with_windows(on),
            SettingsAction::FinishGetStarted => self.finish_get_started(),
            SettingsAction::ShowGetStarted => self.show_get_started(),
            SettingsAction::Handover => self.hand_over(),
            SettingsAction::ExportSetup => self.export_setup(),
            SettingsAction::ImportSetup => self.import_setup(),
            SettingsAction::ExportPart(index) => self.toggle_export_part(index),
            SettingsAction::SaveExport => self.save_export(),
            SettingsAction::CancelExport => self.cancel_export(),
            SettingsAction::ImportPagesReplace(replace) => self.set_import_mode(replace),
            SettingsAction::ConfirmImport => self.confirm_import(),
            SettingsAction::CancelImport => self.cancel_import(),
            SettingsAction::RemoveUnusedPictures => self.remove_unused_pictures(),
            SettingsAction::RestorePictures => self.restore_pictures(),
            SettingsAction::Hive(action) => self.act_on_hive_editor(action),
            SettingsAction::PickStartButtonPicture => {
                self.pick_path_for(PathUse::StartButtonPicture, crate::ui::PathKind::File)
            }
            SettingsAction::Browse { row, kind } => {
                self.pick_path_for(PathUse::EditorField(row), kind)
            }
            SettingsAction::ResetKeys { label, keys } => {
                let operations = keys.into_iter().map(crate::config::reset_operation).collect();
                self.commit_settings_change(label, operations, None, None);
            }
            SettingsAction::PickCalendarFile(slot) => {
                self.pick_path_for(PathUse::CalendarFile(slot), crate::ui::PathKind::File)
            }
            SettingsAction::MoveTrayIcon { id, to_bar } => {
                let place = if to_bar { crate::config::TrayPlace::Bar } else { crate::config::TrayPlace::Hidden };
                self.move_tray_icon(id, place, None);
            }
            SettingsAction::TrayUseDefault(id) => self.tray_use_default(id),
            SettingsAction::PickSnapFolder { recordings } => self.pick_snap_folder(recordings),
            SettingsAction::Taskbar(action) => self.act_on_taskbar_action(action),
            SettingsAction::Ring(action) => self.act_on_ring_action(action),
            SettingsAction::Board(action) => self.act_on_board_action(action),
            _ => {}
        }
    }
}
