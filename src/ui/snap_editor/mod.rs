//! The Hexsnap editor as drawn: its title bar with Undo and Redo and the
//! three caption buttons (`caption`), the property strip under it with the
//! armed tool's parts on the left (`strip`, drawn by `strip_draw` and
//! `strip_cells`) and Copy, Save as... and Done on the right (`done_button`,
//! the Done menu included), the tool rail (`rail`) and the status bar
//! (`status_bar`, with the zoom menu in `zoom_menu`), where each sits
//! (`layout`) and what each click asks (`target`, `choice`). The canvas between
//! them shows the document (`draw_canvas`, which paints it through `paint`
//! and the paths kept in `paint_cache`, under the zoom and pan of `view`; the
//! wheel, the pan, the zoom keys and the pointer's drags are in
//! `canvas_input`). A drag of a drawing tool is a `gesture`, made into a mark
//! with the width and ink of `tools`. With Select armed a press selects and
//! drags (`select`, whose edits are `edit` and whose frames and grips are
//! `select_chrome`; a text's side grips set its width in `text_wrap`), the
//! pointer shows the shape of what it is over (`pointer`), and the keys
//! (`keys`) arm tools, walk the undo, edit the selection and walk a Tab ring
//! over the rail and strip. The Crop tool edits a rectangle over the still
//! and applies it to the document (`crop`). The view holds what the chrome
//! remembers between frames: the armed tool and its ink, thickness and
//! toggles, what Done does, the zoom, the pointer's place, the selection,
//! what the last Copy or Save as came to, and the places the last frame drew,
//! which the pointer is tested against. The tips of the rail's cells and of
//! Done are in `tip`. The Text tool types in a box (`text_box`, drawn by
//! `text_box_draw`, its caret blinking by `caret_blink`, its text selected
//! by the pointer in `text_pointer`) over the text model of `mark_text`,
//! sharing its text with the clipboard (`text_clip`). The custom ink cell
//! opens a popup choosing its colour (`ink_popup`, drawn by `ink_popup_draw`,
//! with its keys in `ink_popup_keys`). Closing an edited capture asks first,
//! in a band under the strip (`close_band`).

// Submodules.
mod canvas_input;
mod caption;
mod caret_blink;
mod choice;
mod close_band;
mod crop;
mod crop_draw;
#[cfg(test)]
mod crop_tests;
#[cfg(test)]
mod crop_view_tests;
mod done_button;
mod draw;
mod draw_canvas;
mod edit;
mod gesture;
#[cfg(test)]
mod hide_tests;
mod ink_popup;
mod ink_popup_draw;
#[cfg(test)]
mod ink_popup_edit_tests;
mod ink_popup_keys;
#[cfg(test)]
mod ink_popup_tests;
mod keys;
mod layout;
mod mark_text;
mod paint;
mod paint_cache;
mod pointer;
mod rail;
mod select;
mod select_chrome;
mod status_bar;
mod strip;
mod strip_cells;
mod strip_draw;
mod target;
mod text_box;
mod text_box_draw;
#[cfg(test)]
mod text_box_tests;
mod text_clip;
#[cfg(test)]
mod text_drag_tests;
mod text_pointer;
mod text_wrap;
mod tip;
mod tools;
mod view;
mod zoom_menu;

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::{
    EditorDone, EditorInk, EditorState, EditorThickness, EditorTool, FamilyThickness, HexColour, HighlighterInk,
};
use crate::render::{LogicalPoint, LogicalRect};
use crate::screen_tools::{EditLabel, Handle, MarkId, StillRect, VirtualPoint};
use caret_blink::CaretBlink;
use gesture::Gesture;
use crop::CropState;
use ink_popup::InkPopup;
use paint_cache::PathCache;
use select::{Drag, Look};
use text_box::TextBox;
use tools::MarkNote;
use view::ZoomView;

pub use canvas_input::ZoomKey;
pub use caret_blink::CaretTimer;
pub use close_band::BandKey;
pub use draw::{EditorLook, draw_snap_editor};
pub use draw_canvas::EditorScene;
pub use keys::EditorKey;
#[cfg(test)]
pub use layout::EDITOR_MINIMUM;
pub use layout::{EDITOR_CAPTION_HEIGHT, caption_cells, minimum_size, open_size};
pub use mark_text::BoxKey;
pub use paint::{BaseStill, paint_document};
pub use pointer::EditorPointer;
pub use strip::HideStyle;
pub use target::{CaptionPart, EditorOutcome, EditorTarget};
pub use text_clip::{ClipKey, TextClipboard};
pub use tip::EditorTipOwner;

/// The dots per inch at which a DIP is a device pixel.
const BASE_DPI: f32 = 96.0;

/// The editor's chrome: what is armed, what the pointer is over, and where
/// the last frame put everything.
#[derive(Clone, Debug)]
pub struct EditorView {
    tool: EditorTool,
    ink: EditorInk,
    highlighter_ink: HighlighterInk,
    custom_ink: Option<HexColour>,
    /// The custom ink's popup while open, and whether it offers Pick from
    /// screen.
    ink_popup: Option<InkPopup>,
    offers_pick: bool,
    thickness: FamilyThickness,
    done: EditorDone,
    /// Whether the capture went to a file: Done then has its two choices,
    /// else it only updates the clipboard.
    saving: bool,
    /// An output is under way: Copy, Save as and Done wait for it.
    busy: bool,
    /// The Arrow's Line toggle and the Text's Plate toggle.
    line: bool,
    plate: bool,
    hide: HideStyle,
    block: EditorThickness,
    /// The still's size in pixels, and where it sits in the canvas.
    still: (u32, u32),
    /// Still pixels to a DIP of the screen the capture was taken on: the
    /// thicknesses are in DIPs, a mark's widths in still pixels.
    capture_scale: f32,
    zoom: ZoomView,
    /// The drag of a drawing tool, while the button is down.
    gesture: Option<Gesture>,
    /// The Crop tool's rectangle and drag.
    crop: CropState,
    /// What the status bar says of the last drag, when it made no mark.
    note: Option<MarkNote>,
    /// What the last output came to, said in the status bar, and whether
    /// it failed.
    outcome: Option<(String, bool)>,
    /// The marks' paths between frames; dropped with the device.
    paths: PathCache,
    hover: Option<EditorTarget>,
    pressed: Option<EditorTarget>,
    menu_open: bool,
    zoom_menu_open: bool,
    /// The band asking before the window closes, while it shows: its
    /// focused button.
    band: Option<close_band::BandChoice>,
    /// The steps Undo and Redo would walk, named; none when they have none.
    undo: Option<EditLabel>,
    redo: Option<EditLabel>,
    /// The marks selected, the strip's view of them, the drag editing them,
    /// the grip under the pointer, and the cell the Tab ring rests on.
    selection: Vec<MarkId>,
    look: Option<Look>,
    drag: Option<Drag>,
    grip: Option<(MarkId, Handle)>,
    focus: Option<EditorTarget>,
    /// The selection a held arrow is moving, and how far it has moved it.
    nudged: Option<(Vec<MarkId>, (f32, f32))>,
    /// The Text tool's open box, and when and where the last press on the
    /// canvas went down, which a double click is told by.
    text_box: Option<TextBox>,
    last_press: Option<(Instant, VirtualPoint)>,
    /// The box and zoom the system caret was last placed for, and the drawn
    /// caret's blink.
    caret_key: Option<(Option<TextBox>, ZoomView)>,
    blink: CaretBlink,
    /// The window is the one in front, and is maximized.
    active: bool,
    maximized: bool,
    hits: Vec<(LogicalRect, EditorTarget)>,
    /// How far right the strip's parts reached in the last frame.
    strip_reach: f32,
}

impl EditorView {
    /// A view for a still of `still` pixels taken at `dpi`, armed as `state`
    /// remembers; Done has two choices when the capture `saving` to a file.
    pub fn restored(state: &EditorState, still: (u32, u32), dpi: u32, saving: bool) -> EditorView {
        EditorView {
            tool: state.tool.restored(),
            ink: state.ink,
            highlighter_ink: state.ink_highlighter,
            custom_ink: state.custom_ink,
            ink_popup: None,
            offers_pick: false,
            thickness: state.thickness,
            done: state.done,
            saving,
            busy: false,
            line: false,
            plate: true,
            hide: HideStyle::Solid,
            block: EditorThickness::Medium,
            still,
            capture_scale: dpi as f32 / BASE_DPI,
            zoom: ZoomView::new(still, dpi),
            gesture: None,
            crop: CropState::at(StillRect { left: 0.0, top: 0.0, right: still.0 as f32, bottom: still.1 as f32 }),
            note: None,
            outcome: None,
            paths: PathCache::default(),
            hover: None,
            pressed: None,
            menu_open: false,
            zoom_menu_open: false,
            band: None,
            undo: None,
            redo: None,
            selection: Vec::new(),
            look: None,
            drag: None,
            grip: None,
            focus: None,
            nudged: None,
            text_box: None,
            last_press: None,
            caret_key: None,
            blink: CaretBlink::default(),
            active: false,
            maximized: false,
            hits: Vec::new(),
            strip_reach: 0.0,
        }
    }

    /// Whether `target` is under the pointer, and whether it is held down.
    fn is_hot(&self, target: EditorTarget) -> (bool, bool) {
        (self.hover == Some(target), self.pressed == Some(target))
    }

    /// The window is in front, and whether it is maximized.
    pub fn set_window(&mut self, active: bool, maximized: bool) {
        (self.active, self.maximized) = (active, maximized);
    }

    /// The device is new: the paths and layouts built for the old one go.
    pub fn forget_paths(&mut self) {
        self.paths.clear();
    }

    /// Still pixels to a DIP of the screen the capture was taken on.
    pub fn capture_scale(&self) -> f32 {
        self.capture_scale
    }

    /// The target the last frame drew at `point`, the one drawn last when
    /// they overlap.
    pub fn target_at(&self, point: LogicalPoint) -> Option<EditorTarget> {
        self.hits.iter().rev().find(|(bounds, _)| bounds.contains(point)).map(|(_, target)| *target)
    }

    /// The pointer moved over `target`; whether the view changed.
    pub fn hover(&mut self, target: Option<EditorTarget>) -> bool {
        std::mem::replace(&mut self.hover, target) != target
    }

    /// The controls drawn in the title bar as the last frame placed them,
    /// which take clicks rather than drag the window.
    pub fn caption_controls(&self) -> Vec<LogicalRect> {
        let in_caption = |target: &EditorTarget| matches!(target, EditorTarget::Undo | EditorTarget::Redo);
        self.hits.iter().filter(|(_, target)| in_caption(target)).map(|(bounds, _)| *bounds).collect()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EditorTarget, EditorView};
    use crate::config::{EditorState, EditorTool};
    use crate::render::{LogicalPoint, LogicalRect};

    fn view() -> EditorView {
        EditorView::restored(&EditorState::default(), (800, 450), 96, true)
    }

    #[test]
    fn a_view_opens_armed_as_the_remembered_state_says_and_crop_and_hide_come_back_as_select() {
        let remembered = EditorState { tool: EditorTool::Highlighter, ..EditorState::default() };
        assert_eq!(EditorView::restored(&remembered, (800, 450), 96, true).tool, EditorTool::Highlighter);
        for tool in [EditorTool::Crop, EditorTool::Hide] {
            let state = EditorState { tool, ..EditorState::default() };
            assert_eq!(EditorView::restored(&state, (800, 450), 96, true).tool, EditorTool::Select, "{tool:?}");
        }
    }

    #[test]
    fn the_pointer_finds_the_target_drawn_last_where_two_overlap() {
        let mut view = view();
        let whole = LogicalRect { left: 0.0, top: 0.0, right: 100.0, bottom: 100.0 };
        let part = LogicalRect { left: 10.0, top: 10.0, right: 20.0, bottom: 20.0 };
        view.hits = vec![(whole, EditorTarget::Copy), (part, EditorTarget::Done)];
        assert_eq!(view.target_at(LogicalPoint { x: 15.0, y: 15.0 }), Some(EditorTarget::Done));
        assert_eq!(view.target_at(LogicalPoint { x: 50.0, y: 50.0 }), Some(EditorTarget::Copy));
        assert_eq!(view.target_at(LogicalPoint { x: 150.0, y: 50.0 }), None);
        assert!(view.hover(Some(EditorTarget::Copy)) && !view.hover(Some(EditorTarget::Copy)));
    }
}
