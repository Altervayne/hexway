//! The host timers of the screen tools: the wait for a grab's frozen
//! screens, the rest before a bar control's tip, the overlay's cues,
//! Hexsnap's chip, a recording's run, the step of the modules history
//! window's Undo, the clipboard history's next write, its paste and its panel's steps. They route
//! through one tick of the app-wide table.

// -- Crate Imports --
use crate::platform::TimerId;

/// The one-shot end of the wait for a screen tool's frozen screens.
pub(in crate::app::state) const GRAB_DEADLINE_TIMER: TimerId = TimerId(50);
/// The one-shot end of the pointer's rest on a screen tool bar's control,
/// after which its tip shows, then of the tip's stay once the pointer left.
pub(in crate::app::state) const OVERLAY_TIP_TIMER: TimerId = TimerId(52);
/// The one-shot wake for the soonest end of a screen tool's cues: the accent
/// on a new freeze or a pick, and the close's fade.
pub(in crate::app::state) const OVERLAY_CUE_TIMER: TimerId = TimerId(53);
/// The one-shot wake of Hexsnap's chip: a delay's next second, or the end of
/// the chip's stay.
pub(in crate::app::state) const SNAP_CHIP_TIMER: TimerId = TimerId(55);
/// The wake of a recording's run: a countdown's second, the clock's next
/// second, Discard's arming, or a deadline of its recorder.
pub(in crate::app::state) const RECORDING_TIMER: TimerId = TimerId(58);
/// The repeating step of the history window's foot and confirms: a removal's
/// Undo counting down, a notice ending, an inline confirm arming.
pub(in crate::app::state) const HISTORY_UNDO_TIMER: TimerId = TimerId(60);
/// The repeating look, on a Hexsnap editor's own window, at whether an edit
/// has rested long enough for the clipboard to take it; the editor routes it.
pub(in crate::app::state) const EDITOR_FOLLOW_TIMER: TimerId = TimerId(64);
/// The repeating blink, on a Hexsnap editor's own window, of an open text
/// box's caret; the editor routes it.
pub(in crate::app::state) const EDITOR_CARET_TIMER: TimerId = TimerId(66);
/// The end of the wait before the clipboard history's index is written.
pub(in crate::app::state) const CLIPBOARD_SAVE_TIMER: TimerId = TimerId(73);
/// The repeating look, while an item of the clipboard history is being pasted,
/// at whether its keys may go.
pub(in crate::app::state) const CLIPBOARD_PASTE_TIMER: TimerId = TimerId(74);
/// The repeating step of the clipboard history's panel: a delete's Undo
/// counting down, or an ask arming.
pub(in crate::app::state) const CLIPBOARD_BOARD_TIMER: TimerId = TimerId(77);

/// The work one of these timers asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum ToolTick {
    /// A screen tool's frozen screens may be late.
    GrabDeadline,
    /// A screen tool's bar control was rested on, or its tip's stay ended.
    OverlayTip,
    /// A screen tool's accent or close fade has run.
    OverlayCue,
    /// Hexsnap's chip: a delay's second, or its stay ended.
    SnapChip,
    /// A recording's run has something to do.
    Recording,
    /// A step of the history window's Undo, notice or confirm.
    HistoryUndo,
    /// The clipboard history's index is due to be written.
    ClipboardSave,
    /// A paste from the clipboard history is due a look.
    ClipboardPaste,
    /// A step of the clipboard history's panel.
    ClipboardBoard,
}

/// The work `timer` asks for, when it is one of these.
pub(in crate::app::state) fn tool_tick(timer: TimerId) -> Option<ToolTick> {
    match timer {
        GRAB_DEADLINE_TIMER => Some(ToolTick::GrabDeadline),
        OVERLAY_TIP_TIMER => Some(ToolTick::OverlayTip),
        OVERLAY_CUE_TIMER => Some(ToolTick::OverlayCue),
        SNAP_CHIP_TIMER => Some(ToolTick::SnapChip),
        RECORDING_TIMER => Some(ToolTick::Recording),
        HISTORY_UNDO_TIMER => Some(ToolTick::HistoryUndo),
        CLIPBOARD_SAVE_TIMER => Some(ToolTick::ClipboardSave),
        CLIPBOARD_PASTE_TIMER => Some(ToolTick::ClipboardPaste),
        CLIPBOARD_BOARD_TIMER => Some(ToolTick::ClipboardBoard),
        _ => None,
    }
}
