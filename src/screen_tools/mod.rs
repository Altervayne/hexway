//! The screen tools' logic, pure std: no window, no device, no drawing. Each
//! tool runs on frames frozen from every screen, so what it reads and finds is
//! a function of those pixels and testable without a screen. The shared
//! session (`session`) holds the frames and folds the overlays' input into
//! intents its host carries out; the edge finder (`edges`) reads where like
//! pixels end; Hexspan, the screen ruler (`span`), measures on the frames,
//! and Hexpick, the colour picker (`pick`), reads colours from them. What
//! Hexsnap saves is named, cut from the frames and hit-tested here too
//! (`snap`).

// Submodules.
mod edges;
mod magnetism;
mod pick;
mod session;
mod snap;
mod span;
#[cfg(test)]
mod test_support;

// Re-exported for the overlays' host in `app` and their drawing in `ui`.
pub(crate) use pick::pick_tool::{PickAction, PickTool};
pub(crate) use pick::zoom::{Loupe, Zoom};
pub(crate) use session::frame_set::{Frame, FrameSet, Pixel, VirtualPoint, VirtualRect};
pub(crate) use session::session_state::{CloseReason, Intent, Phase, SessionInput, SessionState, drag_threshold};
pub(crate) use snap::audio_fill::{AudioFill, SOUND_CHANNELS, SoundBlock, SoundPacket};
pub(crate) use snap::audio_mix::AudioMix;
pub(crate) use snap::sound_time::{FrameLag, SEED_WINDOW, clock_units, packet_start};
pub(crate) use snap::box_index::BoxIndex;
pub(crate) use snap::click_rings::{Click, ClickButton, Ring, RingSet};
pub(crate) use snap::crop::{crop, fit_within, stitch};
pub(crate) use snap::file_name::{
    EXPORT_PARTIAL_EXTENSION, FileKind, MAXIMUM_SUFFIX, StampTime, file_stem, is_export_partial, is_sweepable, numbered_name,
};
pub(crate) use snap::recognized_text::{RecognizedText, recognition_size, recognized};
pub(crate) use snap::pre_record::{MicrophoneAccess, PreRecord, SoundOffer};
pub(crate) use snap::record_area::{HARDWARE_LIMIT, SOFTWARE_LIMIT, encoded_size, recorded_area};
pub(crate) use snap::record_chrome::{HeldNote, bar_place, border_strips, centred_in, dragged_place, held_note, strip_withheld};
pub(crate) use snap::record_flow::{FlowEvent, FlowStep, RecordFlow, RecordStage, Track, Tracks};
#[cfg(test)]
pub(crate) use snap::record_flow::DISCARD_ARM;
pub(crate) use snap::record_space::{SpaceChecks, StartSpace, keeps_recording, start_space};
pub(crate) use snap::record_timeline::{FRAMES_PER_SECOND, RecordTimeline};
pub(crate) use snap::capture_kinds::{Desk, Held, SnapAction, SnapKind, SnapMode, SnapOffer, SnapStage};
pub(crate) use snap::delay::{Countdown, DELAYS};
pub(crate) use snap::editor::{
    BLOCK_SIZES, Document, EditLabel, Handle, Hit, MAX_TEXT_CHARS, Mark, MarkId, MarkKind, MarkTag, PixelLedger, Refusal, StillPoint, StillRect,
    arrow_head, dragged, grip_shape_of, handles, hit_at,
};
pub(crate) use snap::editor::{KeptRanges, TimeSpan, ms_of_tick, snap_ms, tick_of_ms};
pub(crate) use snap::editor::DocumentState;
pub(crate) use snap::editor::scaled_blocks;
#[cfg(test)]
pub(crate) use snap::editor::blocks;
pub(crate) use snap::video::{ExportPlan, PieceCut, SoundPiece, sound_pieces, source_rate};
pub(crate) use snap::video::{export_estimate, export_has_room};
pub(crate) use snap::selection::{Selection, Taken, is_empty};
pub(crate) use snap::control_roles::{ControlRole, control_role};
pub(crate) use snap::smart_area::{ElementKind, FoundArea, FoundElements};
pub(crate) use snap::grip_shape::{CursorFacts, GripShape, OverlayCursor, overlay_cursor};
pub(crate) use snap::snap_tool::SnapTool;
pub(crate) use snap::take_area::DoubleClick;
pub(crate) use snap::window_hits::{HitWindow, uncapturable_in};
#[cfg(test)]
pub(crate) use snap::window_hits::window_at;
pub(crate) use snap::window_snap::{Catch, Side as SnapSide};
pub(crate) use edges::{Axis, Run};
pub(crate) use magnetism::effective_snapping;
pub(crate) use span::measure::{LineMeasure, Reading};
pub(crate) use span::shown::{Measured, SnappedEdge};
pub(crate) use span::span_tool::{Mode, Modifiers, SpanAction, SpanTool};
pub(crate) use span::units::{Unit, in_unit, number_text, scale_percent};

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one part of a tool or the session; the cap counts the
    // lines above a file's test module, for every `.rs` file under this
    // directory.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_screen_tools_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/screen_tools", MAXIMUM_CODE_LINES_PER_FILE);
    }

    #[test]
    fn no_screen_tools_file_reaches_past_std() {
        // Built from parts, so this file does not name what it forbids.
        let forbidden = [["windows", "::"], ["uns", "afe"], ["crate::", "platform"], ["crate::", "ui"], ["crate::", "render"]]
            .map(|parts| parts.concat());
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/screen_tools");
        let mut files = Vec::new();
        crate::line_cap::rust_files_under(&directory, &mut files);
        assert!(files.iter().any(|path| path.parent() != Some(directory.as_path())), "the walk reached no subfolder");
        for path in &files {
            let contents = std::fs::read_to_string(path).expect("source file is readable");
            let shown = path.strip_prefix(&directory).unwrap_or(path).display();
            for word in &forbidden {
                assert!(!contents.contains(word.as_str()), "src/screen_tools/{shown} names `{word}`");
            }
        }
    }
}
