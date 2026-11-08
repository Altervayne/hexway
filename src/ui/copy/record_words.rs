//! Hexsnap's recording words: the pre-record bar on a held area and what it
//! notes about the area, the control bar from the countdown to the Discard
//! confirm, and the chip a recording leaves, or the line it says when it
//! did not start, was discarded or stopped on its own; the chip a recording
//! a crash cut short leaves at the next start, and the Snip item's tip while
//! one records. Times and file names are code; sizes take the language's
//! units and decimal mark.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

pub const RECORD_RECORD: TextKey = TextKey::new("hexsnap.record.record");
pub const RECORD_COUNTDOWN: TemplateKey<1> = TemplateKey::new("hexsnap.record.countdown", ["value"]);
pub const RECORD_COUNTDOWN_OFF: TextKey = TextKey::new("hexsnap.record.countdown_off");
/// The countdown menu's last entry, and that entry while a value is typed in
/// it. `{value}`: what is typed.
pub const RECORD_COUNTDOWN_OTHER: TextKey = TextKey::new("hexsnap.record.countdown_other");
pub const RECORD_COUNTDOWN_EDIT: TemplateKey<1> = TemplateKey::new("hexsnap.record.countdown_edit", ["value"]);
pub const RECORD_MICROPHONE: TextKey = TextKey::new("hexsnap.record.microphone");
pub const RECORD_SYSTEM_SOUND: TextKey = TextKey::new("hexsnap.record.system_sound");
pub const RECORD_TRACK_ON: TextKey = TextKey::new("hexsnap.record.track_on");
pub const RECORD_TRACK_OFF: TextKey = TextKey::new("hexsnap.record.track_off");
/// The microphone's toggle when Windows keeps apps from it, and when there
/// is none.
pub const RECORD_TRACK_BLOCKED: TextKey = TextKey::new("hexsnap.record.track_blocked");
pub const RECORD_TRACK_ABSENT: TextKey = TextKey::new("hexsnap.record.track_absent");
pub const RECORD_AREA: TemplateKey<1> = TemplateKey::new("hexsnap.record.area", ["size"]);
pub const RECORD_TOO_SMALL: TextKey = TextKey::new("hexsnap.record.too_small");
pub const RECORD_SCALED_DOWN: TextKey = TextKey::new("hexsnap.record.scaled_down");
pub const RECORD_MOVED_IN: TemplateKey<1> = TemplateKey::new("hexsnap.record.moved_in", ["value"]);
pub const RECORD_HIDDEN_APP: TemplateKey<1> = TemplateKey::new("hexsnap.record.hidden_app", ["app"]);
pub const RECORD_RECORDING_IN: TemplateKey<1> = TemplateKey::new("hexsnap.record.recording_in", ["seconds"]);
pub const RECORD_STARTING: TextKey = TextKey::new("hexsnap.record.starting");
pub const RECORD_CANCEL: TextKey = TextKey::new("hexsnap.record.cancel");
pub const RECORD_PAUSE: TextKey = TextKey::new("hexsnap.record.pause");
pub const RECORD_RESUME: TextKey = TextKey::new("hexsnap.record.resume");
pub const RECORD_PAUSED: TextKey = TextKey::new("hexsnap.record.paused");
pub const RECORD_STOP: TextKey = TextKey::new("hexsnap.record.stop");
pub const RECORD_DISCARD: TextKey = TextKey::new("hexsnap.record.discard");
pub const RECORD_DISCARD_ASK: TextKey = TextKey::new("hexsnap.record.discard_ask");
pub const RECORD_KEEP_RECORDING: TextKey = TextKey::new("hexsnap.record.keep_recording");
pub const RECORD_MEGABYTES: TemplateKey<1> = TemplateKey::new("hexsnap.record.megabytes", ["value"]);
pub const RECORD_GIGABYTES: TemplateKey<1> = TemplateKey::new("hexsnap.record.gigabytes", ["value"]);
pub const RECORD_SAVED: TextKey = TextKey::new("hexsnap.record.saved");
pub const RECORD_LENGTH_SIZE: TemplateKey<2> = TemplateKey::new("hexsnap.record.length_size", ["length", "size"]);
pub const RECORD_WITHOUT_SOUND: TemplateKey<1> = TemplateKey::new("hexsnap.record.without_sound", ["detail"]);
pub const RECORD_WITHOUT_MICROPHONE: TemplateKey<1> = TemplateKey::new("hexsnap.record.without_microphone", ["detail"]);
pub const RECORD_WITHOUT_EITHER: TemplateKey<1> = TemplateKey::new("hexsnap.record.without_either", ["detail"]);
pub const RECORD_COPY_FILE: TextKey = TextKey::new("hexsnap.record.copy_file");
pub const RECORD_NOT_SAVED: TextKey = TextKey::new("hexsnap.record.not_saved");
pub const RECORD_KEPT_AS: TemplateKey<1> = TemplateKey::new("hexsnap.record.kept_as", ["file"]);
pub const RECORD_DISK_FULL: TextKey = TextKey::new("hexsnap.record.disk_full");
pub const RECORD_SCREENS_CHANGED: TextKey = TextKey::new("hexsnap.record.screens_changed");
pub const RECORD_STOPPED: TextKey = TextKey::new("hexsnap.record.stopped");
pub const RECORD_DISCARDED: TextKey = TextKey::new("hexsnap.record.discarded");
pub const RECORD_NOT_DISCARDED: TextKey = TextKey::new("hexsnap.record.not_discarded");
pub const RECORD_STILL_SAVING: TextKey = TextKey::new("hexsnap.record.still_saving");
pub const RECORD_CHROME_LOST: TextKey = TextKey::new("hexsnap.record.chrome_lost");
pub const RECORD_NOTHING: TextKey = TextKey::new("hexsnap.record.nothing");
pub const RECORD_NO_FOLDER: TextKey = TextKey::new("hexsnap.record.no_folder");
pub const RECORD_NO_SPACE: TextKey = TextKey::new("hexsnap.record.no_space");
pub const RECORD_NO_ENCODER: TextKey = TextKey::new("hexsnap.record.no_encoder");
pub const RECORD_NOT_STARTED: TextKey = TextKey::new("hexsnap.record.not_started");
pub const RECORD_NO_CHROME: TextKey = TextKey::new("hexsnap.record.no_chrome");
pub const RECORD_CANCELLED_SCREENS: TextKey = TextKey::new("hexsnap.record.cancelled_screens");
pub const RECORD_FILE_NOT_COPIED: TextKey = TextKey::new("hexsnap.record.file_not_copied");
pub const RECORD_INTERRUPTED: TextKey = TextKey::new("hexsnap.record.interrupted");
pub const RECORD_CLICK_TO_STOP: TextKey = TextKey::new("hexsnap.record.click_to_stop");
pub const RECORD_QUITTING: TextKey = TextKey::new("hexsnap.record.quitting");
pub const HINT_RECORD: TextKey = TextKey::new("hint.record");
