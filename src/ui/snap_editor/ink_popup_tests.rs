//! The custom ink's popup: the cell that opens and closes it, its HEX field
//! and what it reads as a colour, its tracks by key and by pointer, the keys
//! that walk it, a pick that lands in it, and its drawing in both styles and
//! both languages.

// -- Crate Imports --
use super::ink_popup::CUSTOM_CELL;
use super::{EditorOutcome, EditorTarget, EditorView, TextClipboard};
use crate::config::{BarStyle, EditorInk, EditorState, EditorTool, HexColour};
use crate::locale::Catalog;
use crate::render::theme::{InstrumentPalette, Palette};
use crate::render::{LogicalPoint, LogicalRect, RenderDevice};
use crate::screen_tools::{Document, MarkKind, Pixel, StillRect};
use crate::ui::snap_editor::{BaseStill, EDITOR_MINIMUM, EditorLook, EditorScene, draw_snap_editor};
use crate::ui::start::{StartKey, StartKeyEvent, StartModifiers};

pub(super) const PLAIN: StartModifiers = StartModifiers { shift: false, control: false, alt: false };
const SHIFT: StartModifiers = StartModifiers { shift: true, ..PLAIN };
pub(super) const CUSTOM: EditorTarget = EditorTarget::Ink(CUSTOM_CELL);
/// Where the tests lay the hue track: far wider than its caps.
pub(super) const TRACK: LogicalRect = LogicalRect { left: 100.0, top: 200.0, right: 300.0, bottom: 224.0 };

/// A clipboard of the test's own.
#[derive(Default)]
pub(super) struct FakeClipboard {
    held: Option<String>,
    asked: bool,
}

impl TextClipboard for FakeClipboard {
    fn put(&mut self, text: String) {
        self.held = Some(text);
    }

    fn ask(&mut self) {
        self.asked = true;
    }
}

/// A Pen view of an 800 x 450 still.
pub(super) fn pen() -> EditorView {
    let mut view = EditorView::restored(&EditorState::default(), (800, 450), 96, true);
    view.tool = EditorTool::Pen;
    view
}

pub(super) fn click(view: &mut EditorView, target: EditorTarget) -> EditorOutcome {
    view.press(Some(target));
    view.release(Some(target))
}

/// The popup's parts as a frame lays them, Pick from screen when `pick`.
pub(super) fn lay_out(view: &mut EditorView, pick: bool) {
    let row = |index: usize| LogicalRect { top: TRACK.top + 28.0 * index as f32, bottom: TRACK.bottom + 28.0 * index as f32, ..TRACK };
    view.hits = vec![
        (LogicalRect { left: 90.0, top: 150.0, right: 370.0, bottom: 330.0 }, EditorTarget::InkPopup),
        (LogicalRect { left: 160.0, top: 160.0, right: 360.0, bottom: 188.0 }, EditorTarget::InkHex),
        (row(0), EditorTarget::InkTrack(0)),
        (row(1), EditorTarget::InkTrack(1)),
        (row(2), EditorTarget::InkTrack(2)),
    ];
    if pick {
        view.hits.push((LogicalRect { left: 100.0, top: 290.0, right: 360.0, bottom: 322.0 }, EditorTarget::PickInk));
    }
}

pub(super) fn key(view: &mut EditorView, key: StartKey, modifiers: StartModifiers) -> EditorOutcome {
    view.ink_popup_key(StartKeyEvent::Pressed { key, modifiers, repeat: false }, &mut FakeClipboard::default()).outcome
}

fn type_in(view: &mut EditorView, text: &str) {
    for character in text.chars() {
        view.ink_popup_key(StartKeyEvent::Character(character), &mut FakeClipboard::default());
    }
}

fn field(view: &EditorView) -> (String, bool) {
    let popup = view.ink_popup.as_ref().expect("open");
    (popup.field.text().to_owned(), popup.refused)
}

#[test]
fn the_custom_cell_opens_the_popup_on_the_drawing_ink_with_the_ring_in_its_field_and_a_second_click_closes_it() {
    let mut view = pen();
    assert_eq!(click(&mut view, CUSTOM), EditorOutcome::Nothing);
    assert!(view.holds_ink_popup());
    assert_eq!(view.focus, Some(EditorTarget::InkHex));
    assert_eq!(field(&view), ("#F28C28".to_owned(), false), "the orange it draws with");
    assert_eq!(view.ink, EditorInk::Orange, "no custom colour yet: nothing armed");
    click(&mut view, CUSTOM);
    assert!(!view.holds_ink_popup());
    click(&mut view, EditorTarget::Ink(1));
    assert!(!view.holds_ink_popup() && view.ink == EditorInk::Red, "any other cell only chooses");
}

#[test]
fn the_hex_field_settles_on_six_digits_as_typed_and_refuses_anything_else_once_entered_or_left() {
    let mut view = pen();
    click(&mut view, CUSTOM);
    type_in(&mut view, "#3cc4d8");
    assert_eq!(view.custom_ink, HexColour::parse("#3CC4D8"));
    assert_eq!(view.ink, EditorInk::Custom, "armed as it settles");
    key(&mut view, StartKey::SelectAll, PLAIN);
    type_in(&mut view, "F28C28");
    assert_eq!(view.custom_ink, HexColour::parse("#F28C28"), "the # may be left out");
    for wrong in ["#F28C2G", "#FFF"] {
        key(&mut view, StartKey::SelectAll, PLAIN);
        type_in(&mut view, wrong);
        assert!(!field(&view).1, "{wrong}: no refusal while typing");
        key(&mut view, StartKey::Enter, PLAIN);
        assert!(view.holds_ink_popup() && field(&view).1, "{wrong}: refused on Enter, the popup stays");
        assert_eq!(view.custom_ink, HexColour::parse("#F28C28"), "{wrong}: the last colour stays");
    }
    assert_eq!(field(&view).0, "#FFF", "a G is no hex digit and never typed");
    type_in(&mut view, "1");
    assert!(!field(&view).1, "an edit clears the refusal");
    key(&mut view, StartKey::Backspace, PLAIN);
    key(&mut view, StartKey::Tab, PLAIN);
    assert!(field(&view).1, "leaving it refuses too");
    key(&mut view, StartKey::Escape, PLAIN);
    assert!(!view.holds_ink_popup());
    assert_eq!(view.focus, Some(CUSTOM), "the ring goes back to the cell");
}

#[test]
fn tab_walks_the_field_the_tracks_and_pick_only_when_offered_and_enter_on_pick_asks_for_the_pick() {
    for pick in [true, false] {
        let mut view = pen();
        click(&mut view, CUSTOM);
        lay_out(&mut view, pick);
        let mut walked = Vec::new();
        for _ in 0..5 {
            key(&mut view, StartKey::Tab, PLAIN);
            walked.push(view.focus.expect("a part"));
        }
        let tracks = [EditorTarget::InkTrack(0), EditorTarget::InkTrack(1), EditorTarget::InkTrack(2)];
        let expected: Vec<EditorTarget> = match pick {
            true => tracks.into_iter().chain([EditorTarget::PickInk, EditorTarget::InkHex]).collect(),
            false => tracks.into_iter().chain([EditorTarget::InkHex, EditorTarget::InkTrack(0)]).collect(),
        };
        assert_eq!(walked, expected, "pick {pick}");
        key(&mut view, StartKey::Tab, SHIFT);
        let back = if pick { EditorTarget::PickInk } else { EditorTarget::InkHex };
        assert_eq!(view.focus, Some(back), "Shift+Tab walks back, pick {pick}");
        if pick {
            let held = StartKeyEvent::Pressed { key: StartKey::Enter, modifiers: PLAIN, repeat: true };
            assert_eq!(view.ink_popup_key(held, &mut FakeClipboard::default()).outcome, EditorOutcome::Nothing, "a held Enter asks nothing");
            assert_eq!(key(&mut view, StartKey::Enter, PLAIN), EditorOutcome::PickInk);
            assert!(view.holds_ink_popup(), "the popup stays while the pick runs");
        }
    }
}

#[test]
fn an_arrow_steps_the_track_by_one_and_ten_with_shift_kept_in_range_and_settles_on_the_colour() {
    let mut view = pen();
    view.custom_ink = HexColour::parse("#FF0000");
    click(&mut view, CUSTOM);
    lay_out(&mut view, false);
    let hue = |view: &EditorView| view.ink_popup.as_ref().expect("open").values[0];
    view.focus = Some(EditorTarget::InkTrack(0));
    let left = StartKeyEvent::Pressed { key: StartKey::Left, modifiers: PLAIN, repeat: false };
    let stopped = view.ink_popup_key(left, &mut FakeClipboard::default());
    assert_eq!(hue(&view), 0.0, "red's hue stops at the track's start");
    assert!(!stopped.redraw && stopped.outcome == EditorOutcome::Nothing, "a step that changes nothing draws nothing");
    key(&mut view, StartKey::Right, PLAIN);
    assert_eq!(hue(&view), 1.0);
    key(&mut view, StartKey::Right, SHIFT);
    assert_eq!(hue(&view), 11.0);
    assert_ne!(view.custom_ink, HexColour::parse("#FF0000"), "the step settled");
    assert_eq!(view.ink, EditorInk::Custom);
    view.focus = Some(EditorTarget::InkTrack(1));
    key(&mut view, StartKey::Right, SHIFT);
    assert_eq!(view.ink_popup.as_ref().expect("open").values[1], 1.0, "a full saturation stays full");
    let shown = field(&view).0;
    assert_eq!(HexColour::parse(&shown), view.custom_ink, "the field follows the tracks");
}

#[test]
fn a_held_track_maps_the_pointer_over_its_whole_range_settles_on_release_and_goes_back_when_lost() {
    let mut view = pen();
    click(&mut view, CUSTOM);
    lay_out(&mut view, false);
    let hue = |view: &EditorView| view.ink_popup.as_ref().expect("open").values[0];
    let at = |x: f32| LogicalPoint { x, y: 212.0 };
    view.press(Some(EditorTarget::InkTrack(0)));
    assert!(view.holds_ink_popup(), "a press inside keeps it open");
    assert!(view.hold_track(at(TRACK.left - 50.0)), "the orange's hue moved");
    assert_eq!(hue(&view), 0.0, "the start is the hue's low end");
    assert!(view.drag_track(at(TRACK.right + 50.0)));
    assert_eq!(hue(&view), 360.0, "and the end its high one");
    assert!(view.drag_track(at((TRACK.left + TRACK.right) / 2.0)));
    let middle = hue(&view);
    assert!((middle - 180.0).abs() < 1.0, "the middle is the middle: {middle}");
    assert_eq!(view.release(Some(EditorTarget::InkHex)), EditorOutcome::Nothing, "it settles wherever the button comes up");
    assert_eq!(view.ink, EditorInk::Custom);
    let settled = view.custom_ink;
    view.press(Some(EditorTarget::InkTrack(0)));
    view.hold_track(at(TRACK.left));
    assert!(view.let_go(), "a lost press drops the drag");
    assert_eq!(hue(&view), middle, "and the track goes back");
    assert_eq!(view.custom_ink, settled);
}

#[test]
fn a_press_outside_the_popup_closes_it_and_goes_no_further() {
    let mut view = pen();
    click(&mut view, CUSTOM);
    assert!(view.press(Some(EditorTarget::Tool(EditorTool::Arrow))), "the popup closed");
    assert_eq!(view.release(Some(EditorTarget::Tool(EditorTool::Arrow))), EditorOutcome::Nothing);
    assert!(!view.holds_ink_popup());
    assert_eq!(view.tool, EditorTool::Pen, "the press never armed the tool");
    click(&mut view, CUSTOM);
    assert!(view.escape() && !view.holds_ink_popup(), "Esc closes it first");
}

#[test]
fn a_pick_becomes_the_custom_ink_shown_in_the_open_popup_and_restyles_the_marks_selected() {
    let teal = Pixel { red: 0x3C, green: 0xC4, blue: 0xD8 };
    let mut view = pen();
    click(&mut view, CUSTOM);
    assert_eq!(view.take_picked_ink(teal), EditorOutcome::Nothing, "nothing selected: armed only");
    assert_eq!((view.custom_ink, view.ink), (HexColour::parse("#3CC4D8"), EditorInk::Custom));
    assert_eq!(field(&view), ("#3CC4D8".to_owned(), false));
    let mut document = Document::new(800, 450).expect("a document");
    let bounds = StillRect { left: 10.0, top: 10.0, right: 90.0, bottom: 60.0 };
    let id = document.add(MarkKind::Rectangle { bounds }, Pixel { red: 255, green: 0, blue: 0 }, 4.0).expect("a rectangle");
    view.tool = EditorTool::Select;
    view.select_only(id);
    view.follow(&document);
    let orange = Pixel { red: 0xF2, green: 0x8C, blue: 0x28 };
    assert_eq!(view.take_picked_ink(orange), EditorOutcome::Ink(orange), "the selection takes it");
    assert_eq!(view.remembered().custom_ink, HexColour::parse("#F28C28"), "remembered for the next editor");
}

#[test]
fn the_field_pastes_its_hex_characters_and_copies_its_selection_only_while_it_has_the_ring() {
    let mut view = pen();
    click(&mut view, CUSTOM);
    let mut clipboard = FakeClipboard::default();
    let copy = StartKeyEvent::Pressed { key: StartKey::Copy, modifiers: PLAIN, repeat: false };
    view.ink_popup_key(copy, &mut clipboard);
    assert_eq!(clipboard.held.as_deref(), Some("#F28C28"));
    let paste = StartKeyEvent::Pressed { key: StartKey::Paste, modifiers: PLAIN, repeat: false };
    view.ink_popup_key(paste, &mut clipboard);
    assert!(clipboard.asked);
    assert!(view.paste_in_ink_popup(" #3cc4d8\r\n").is_some());
    assert_eq!(view.custom_ink, HexColour::parse("#3CC4D8"));
    assert_eq!(field(&view), ("#3CC4D8".to_owned(), false), "the field shows the colour pasted");
    for wrong in ["#3CC4D8FF", "x#3cc4d8", "#3CC 4D8", "3CC4D"] {
        assert_eq!(view.paste_in_ink_popup(wrong), Some(EditorOutcome::Nothing), "{wrong}");
        assert_eq!(field(&view), ("#3CC4D8".to_owned(), true), "{wrong}: refused whole, nothing dropped");
        assert_eq!(view.custom_ink, HexColour::parse("#3CC4D8"));
    }
    view.focus = Some(EditorTarget::InkTrack(0));
    assert_eq!(view.paste_in_ink_popup("#000000"), None, "only the field takes a paste");
}

#[test]
fn the_popup_draws_in_both_styles_and_languages_and_answers_with_its_parts_and_closes_with_its_cell() {
    let device = RenderDevice::new().expect("a render device");
    let document = Document::new(800, 450).expect("a document");
    let scene = EditorScene { document: &document, base: BaseStill { key: 1, size: (800, 450), bgra: &[], scale: 1.0 } };
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for style in [BarStyle::Premium, BarStyle::Console] {
            let look = EditorLook { palette: &Palette::CORRIDOR, instrument: &InstrumentPalette::new(Palette::CORRIDOR), style, catalog };
            for (pick, refused) in [(true, false), (false, true)] {
                let mut view = pen();
                view.offer_pick(pick);
                click(&mut view, CUSTOM);
                view.ink_popup.as_mut().expect("open").refused = refused;
                device.draw_pixels(720, 96, |context| draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM, &scene)).expect("drawn");
                let count = |wanted: fn(&EditorTarget) -> bool| view.hits.iter().filter(|(_, target)| wanted(target)).count();
                assert_eq!(count(|target| *target == EditorTarget::InkPopup), 1, "{tag} {style:?}");
                assert_eq!(count(|target| *target == EditorTarget::InkHex), 1);
                assert_eq!(count(|target| matches!(target, EditorTarget::InkTrack(_))), 3);
                assert_eq!(count(|target| *target == EditorTarget::PickInk), usize::from(pick), "{tag} {style:?} pick {pick}");
                assert!(view.holds_ink_popup());
            }
        }
    }
    let mut view = pen();
    click(&mut view, CUSTOM);
    view.tool = EditorTool::Highlighter;
    let look = EditorLook { palette: &Palette::CORRIDOR, instrument: &InstrumentPalette::new(Palette::CORRIDOR), style: BarStyle::Premium, catalog: Catalog::english() };
    device.draw_pixels(720, 96, |context| draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM, &scene)).expect("drawn");
    assert!(!view.holds_ink_popup(), "the highlighter has no custom cell: the popup goes with it");
}
