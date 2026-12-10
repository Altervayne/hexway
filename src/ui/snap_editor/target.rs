//! What the pointer can be over in a Hexsnap editor, and what a click on it
//! asks of the window.

// -- Crate Imports --
use super::close_band::BandChoice;
use super::strip::HideStyle;
use super::video::{CannotEditAct, ChipEnd, ExportAct, TransportPart};
use super::view::ZoomStop;
use crate::config::{EditorDone, EditorTool};
use crate::screen_tools::{MarkId, Pixel};

/// A caption button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaptionPart {
    Minimize,
    Maximize,
    Close,
}

/// A place that answers the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorTarget {
    Caption(CaptionPart),
    Undo,
    Redo,
    Tool(EditorTool),
    /// An ink cell by its place in the tool's row.
    Ink(usize),
    Thickness(usize),
    Block(usize),
    Line,
    Plate,
    Style(HideStyle),
    Apply,
    Cancel,
    Copy,
    SaveAs,
    /// Done's label, which acts with the remembered choice.
    Done,
    /// Done's chevron, which opens its menu.
    DoneMenu,
    DoneChoice(EditorDone),
    /// Save as... in the Done menu of a video.
    DoneSaveAs,
    /// Done's menu plate round its choices, which takes a click and does
    /// nothing.
    DoneNote,
    /// A control of a video's transport row.
    Transport(TransportPart),
    /// The timeline's ruler, bar and lane, where a press moves the playhead.
    Timeline,
    /// The timeline's bar, where a click scrubs and a drag selects a range,
    /// and one end handle of the range selected.
    Bar,
    RangeEnd(ChipEnd),
    /// A text mark's chip in the lane, and one of its end handles.
    Chip(MarkId),
    ChipEnd(MarkId, ChipEnd),
    /// A button of the window that says a recording cannot be edited.
    CannotEdit(CannotEditAct),
    /// A part of the status bar of an export: Cancel, the question's two
    /// answers, or the link after a line.
    Export(ExportAct),
    /// The status bar's out and in cells, its percentage (which opens the
    /// zoom menu) and its Fit word.
    ZoomOut,
    ZoomIn,
    ZoomMenu,
    ZoomFit,
    ZoomChoice(ZoomStop),
    /// The zoom menu's plate under its choices, which takes a click and does
    /// nothing.
    ZoomNote,
    /// The custom ink's popup: its plate, which takes a click and does
    /// nothing, its HEX field, its three tracks by place, and its Pick from
    /// screen button.
    InkPopup,
    InkHex,
    InkTrack(usize),
    PickInk,
    /// A button of the band asking before the window closes.
    Band(BandChoice),
}

/// What a click or a key asks of the window once the view has taken what
/// concerns it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EditorOutcome {
    /// Nothing, or only a change of the view: it draws again.
    #[default]
    Nothing,
    /// An ink or a thickness (0 thin to 2 thick) chosen while marks are
    /// selected, which restyles them.
    Ink(Pixel),
    Thickness(usize),
    Caption(CaptionPart),
    Undo,
    Redo,
    Copy,
    SaveAs,
    /// A transport control of a video: the player's to carry out.
    Transport(TransportPart),
    /// Open the recording, or show it in its folder, from the window that
    /// says it cannot be edited.
    CannotEdit(CannotEditAct),
    /// Cancel, Retry or Show in folder of an export's status bar; its
    /// question's answers come back as Discard and StayOpen.
    Export(ExportAct),
    /// Done, with the choice it acts on.
    Done(EditorDone),
    Apply,
    Cancel,
    /// Pick from screen: Hexpick's pick runs for the custom ink.
    PickInk,
    /// The band asking before the window closes: the edits are let go and
    /// it closes, or it stays open.
    Discard,
    StayOpen,
}
