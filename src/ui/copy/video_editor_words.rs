//! The video editor's words: the dock's Cut button and key letters, the
//! readout's total, the status line of the cuts made, the lines of the Done
//! menu that differ from a still's, and the window that says a recording
//! cannot be edited.

// -- Crate Imports --
use crate::locale::{PluralKey, TemplateKey, TextKey};

/// The dock's Cut button, and the key letters beside the in and out times.
pub const VIDEO_CUT: TextKey = TextKey::new("hexsnap.video_cut");
pub const VIDEO_KEY_IN: TextKey = TextKey::new("hexsnap.video_key_in");
pub const VIDEO_KEY_OUT: TextKey = TextKey::new("hexsnap.video_key_out");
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
/// The window in place of the editor for a recording that cannot be edited.
pub const VIDEO_CANT_TITLE: TextKey = TextKey::new("hexsnap.video_cant_title");
pub const VIDEO_CANT_BODY: TextKey = TextKey::new("hexsnap.video_cant_body");
