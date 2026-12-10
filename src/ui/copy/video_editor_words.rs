//! The video editor's words: the dock's Cut button and key letters, the
//! readout's total, the status line of the cuts made, the lines of the Done
//! menu that differ from a still's, the export's and the player's lines, and
//! the window that says a recording cannot be edited.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

/// The dock's Cut button, and the key letters beside the in and out times.
pub const VIDEO_CUT: TextKey = TextKey::new("hexsnap.video_cut");
pub const VIDEO_KEY_IN: TextKey = TextKey::new("hexsnap.video_key_in");
pub const VIDEO_KEY_OUT: TextKey = TextKey::new("hexsnap.video_key_out");
/// The key letter on the Cut pill over a selected part.
pub const VIDEO_KEY_CUT: TextKey = TextKey::new("hexsnap.video_key_cut");
/// The buttons that set the in and out points, and their short labels for a
/// narrow window.
pub const VIDEO_MARK_START: TextKey = TextKey::new("hexsnap.video_mark_start");
pub const VIDEO_MARK_END: TextKey = TextKey::new("hexsnap.video_mark_end");
pub const VIDEO_MARK_START_SHORT: TextKey = TextKey::new("hexsnap.video_mark_start_short");
pub const VIDEO_MARK_END_SHORT: TextKey = TextKey::new("hexsnap.video_mark_end_short");
/// Cut once a part is set: with the length it takes out as a time, and in
/// seconds for a narrow window.
pub const VIDEO_CUT_LENGTH: TemplateKey<1> = TemplateKey::new("hexsnap.video_cut_length", ["length"]);
pub const VIDEO_CUT_SECONDS: TemplateKey<1> = TemplateKey::new("hexsnap.video_cut_seconds", ["seconds"]);
/// The tip over the timeline's bar while no part is selected.
pub const VIDEO_HINT_SELECT: TextKey = TextKey::new("hexsnap.video_hint_select");
/// The clip's length after the current time in the readout.
pub const VIDEO_TOTAL: TemplateKey<1> = TemplateKey::new("hexsnap.video_total", ["total"]);
/// The status line: the cuts made, the time they removed, the length left;
/// with no cut, the length alone.
pub const VIDEO_CUTS: PluralKey<2> = PluralKey::new("hexsnap.video_cuts", ["removed", "result"]);
pub const VIDEO_NO_CUTS: TemplateKey<1> = TemplateKey::new("hexsnap.video_no_cuts", ["result"]);
/// The status bar's line when Cut would take the whole recording.
pub const VIDEO_CUT_ALL: TextKey = TextKey::new("hexsnap.video_cut_all");
/// The tips of the dock's transport: each control's name, the key beside it
/// showing as a chip.
pub const VIDEO_TIP_BACK: TextKey = TextKey::new("hexsnap.video_tip_back");
pub const VIDEO_TIP_FORWARD: TextKey = TextKey::new("hexsnap.video_tip_forward");
pub const VIDEO_TIP_PLAY: TextKey = TextKey::new("hexsnap.video_tip_play");
pub const VIDEO_TIP_PAUSE: TextKey = TextKey::new("hexsnap.video_tip_pause");
pub const VIDEO_TIP_MUTE: TextKey = TextKey::new("hexsnap.video_tip_mute");
pub const VIDEO_TIP_UNMUTE: TextKey = TextKey::new("hexsnap.video_tip_unmute");
/// The Done menu of a video: the lines under Keep both, Replace and Save as...,
/// and why Replace is off.
pub const VIDEO_KEEP_BOTH_HINT: TextKey = TextKey::new("hexsnap.video_keep_both_hint");
pub const VIDEO_REPLACE: TextKey = TextKey::new("hexsnap.video_replace");
pub const VIDEO_REPLACE_HINT: TextKey = TextKey::new("hexsnap.video_replace_hint");
pub const VIDEO_REPLACE_OFF: TextKey = TextKey::new("hexsnap.video_replace_off");
pub const VIDEO_SAVE_AS_HINT: TextKey = TextKey::new("hexsnap.video_save_as_hint");
/// The status bar while an edited video is exported: its percent, and the
/// question a close or a quit asks with its two answers.
pub const VIDEO_EXPORTING: TemplateKey<1> = TemplateKey::new("hexsnap.video_exporting", ["value"]);
pub const VIDEO_STOP_CLOSE_ASK: TextKey = TextKey::new("hexsnap.video_stop_close_ask");
pub const VIDEO_STOP_QUIT_ASK: TextKey = TextKey::new("hexsnap.video_stop_quit_ask");
pub const VIDEO_KEEP_EXPORTING: TextKey = TextKey::new("hexsnap.video_keep_exporting");
pub const VIDEO_STOP_CLOSE: TextKey = TextKey::new("hexsnap.video_stop_close");
pub const VIDEO_STOP_QUIT: TextKey = TextKey::new("hexsnap.video_stop_quit");
/// What the status bar says once an export wrote nothing, and its Retry.
pub const VIDEO_EXPORT_FAILED: TextKey = TextKey::new("hexsnap.video_export_failed");
pub const VIDEO_EXPORT_NO_SPACE: TemplateKey<2> = TemplateKey::new("hexsnap.video_export_no_space", ["drive", "size"]);
pub const VIDEO_NEEDS_HARDWARE: TextKey = TextKey::new("hexsnap.video_needs_hardware");
pub const VIDEO_RETRY: TextKey = TextKey::new("hexsnap.video_retry");
/// The status bar when the video player stopped and was started again.
pub const VIDEO_PLAYER_AGAIN: TextKey = TextKey::new("hexsnap.video_player_again");
/// The window in place of the editor for a recording that cannot be edited.
pub const VIDEO_CANT_TITLE: TextKey = TextKey::new("hexsnap.video_cant_title");
pub const VIDEO_CANT_BODY: TextKey = TextKey::new("hexsnap.video_cant_body");
