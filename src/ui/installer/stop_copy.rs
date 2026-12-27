//! The words of a Setup that stops for work not saved, a busy Hexway, one in
//! another session, or a new version that does not start, of the version kept
//! from before it, and of an update with nothing to do.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

pub(in crate::ui) const BUSY_EXPORTING: TextKey = TextKey::new("installer.update.exporting");
pub(in crate::ui) const PUT_BACK: TemplateKey<1> =
    TemplateKey::new("installer.button.put_back", ["installed"]);
pub(in crate::ui) const UNSAVED_RECORDING: TextKey = TextKey::new("installer.failure.unsaved_recording");
pub(in crate::ui) const UNSAVED_RECORDING_NEXT: TextKey = TextKey::new("installer.failure.unsaved_recording_next");
pub(in crate::ui) const UNSAVED_EXPORT: TextKey = TextKey::new("installer.failure.unsaved_export");
pub(in crate::ui) const UNSAVED_EXPORT_NEXT: TextKey = TextKey::new("installer.failure.unsaved_export_next");
pub(in crate::ui) const UNSAVED_EDIT: TextKey = TextKey::new("installer.failure.unsaved_edit");
pub(in crate::ui) const UNSAVED_EDIT_NEXT: TextKey = TextKey::new("installer.failure.unsaved_edit_next");
pub(in crate::ui) const NOT_ANSWERING: TextKey = TextKey::new("installer.failure.not_answering");
pub(in crate::ui) const NOT_ANSWERING_NEXT: TextKey = TextKey::new("installer.failure.not_answering_next");
pub(in crate::ui) const MAYBE_RUNNING: TextKey = TextKey::new("installer.failure.maybe_running");
pub(in crate::ui) const MAYBE_RUNNING_NEXT: TextKey = TextKey::new("installer.failure.maybe_running_next");
pub(in crate::ui) const STOP_ROUTINE: TextKey = TextKey::new("installer.failure.busy_routine");
pub(in crate::ui) const STOP_KEEP: TextKey = TextKey::new("installer.failure.busy_keep");
pub(in crate::ui) const STOP_BLUETOOTH: TextKey = TextKey::new("installer.failure.busy_bluetooth");
pub(in crate::ui) const STOP_BUSY_NEXT: TextKey = TextKey::new("installer.failure.busy_next");
pub(in crate::ui) const OTHER_SESSION: TextKey = TextKey::new("installer.failure.other_session");
pub(in crate::ui) const OTHER_SESSION_NEXT: TextKey = TextKey::new("installer.failure.other_session_next");
pub(in crate::ui) const DOES_NOT_START: TemplateKey<1> =
    TemplateKey::new("installer.failure.does_not_start", ["version"]);
pub(in crate::ui) const DOES_NOT_START_NEXT: TemplateKey<1> =
    TemplateKey::new("installer.failure.does_not_start_next", ["installed"]);
pub(in crate::ui) const WENT_BACK: TemplateKey<2> =
    TemplateKey::new("installer.failure.went_back", ["version", "installed"]);
pub(in crate::ui) const WENT_BACK_OPENED: TextKey = TextKey::new("installer.failure.went_back_opened");
pub(in crate::ui) const WENT_BACK_CLOSED: TextKey = TextKey::new("installer.failure.went_back_closed");
pub(in crate::ui) const NOT_PUT_BACK: TemplateKey<1> =
    TemplateKey::new("installer.failure.not_put_back", ["installed"]);
pub(in crate::ui) const NOT_PUT_BACK_NEXT: TextKey = TextKey::new("installer.failure.not_put_back_next");
pub(in crate::ui) const WAY_BACK_TITLE: TemplateKey<1> =
    TemplateKey::new("installer.failure.way_back_title", ["installed"]);
pub(in crate::ui) const WAY_BACK: TemplateKey<1> = TemplateKey::new("installer.failure.way_back", ["version"]);
pub(in crate::ui) const WAY_BACK_NEXT: TemplateKey<1> =
    TemplateKey::new("installer.failure.way_back_next", ["installed"]);
pub(in crate::ui) const GO_ON: TextKey = TextKey::new("installer.button.go_on");
pub(in crate::ui) const NO_UPDATE_TITLE: TextKey = TextKey::new("installer.failure.no_update_title");
pub(in crate::ui) const NO_UPDATE_SAME: TemplateKey<1> =
    TemplateKey::new("installer.failure.no_update_same", ["version"]);
pub(in crate::ui) const NO_UPDATE_NEWER: TemplateKey<2> =
    TemplateKey::new("installer.failure.no_update_newer", ["installed", "version"]);
pub(in crate::ui) const NO_UPDATE_NOT_INSTALLED: TextKey = TextKey::new("installer.failure.no_update_not_installed");
pub(in crate::ui) const NOTHING_CHANGED: TextKey = TextKey::new("installer.failure.nothing_changed");
