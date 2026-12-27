//! Each small surface as it shows at its fullest, and as the pointer leaves
//! it lit.

// -- Crate Imports --
use crate::config::{BarStyle, EditorState};
use crate::locale::Catalog;
use crate::render::theme::{InstrumentPalette, Palette};
use crate::render::{
    Error as RenderError, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalRect, LogicalSize, RenderContext, RenderDevice,
};
use crate::ring::{Aim, Shape as RingShape};
use crate::screen_tools::{Document, Pixel, Tracks, VirtualPoint, VirtualRect, Zoom};
use crate::ui::controls::{ButtonKind, ButtonState, PressLook, draw_button};
use crate::ui::copy::{KeyPart, Phrase};
use crate::ui::glyphs::glyph_instruments::MAGNET;
use crate::ui::glyphs::glyph_set::{LOCK, SEQUENCE};
use crate::ui::hexpick::{PickPainter, PickScreen};
use crate::ui::hexsnap::{CaptureChip, ChipAction, ChipFace, NoteMark, RecordBar, RecordBarFace, chip_size, record_bar_size};
use crate::ui::hover_card::{CARD_MARGIN, CardContent, ChordTipPainter, HoverCardPainter, with_chord_row};
use crate::ui::instruments::bar_state::{BarPhase, BarState};
use crate::ui::instruments::loupe::LoupeShown;
use crate::ui::instruments::readout::{ReadoutRun, draw_readout};
use crate::ui::instruments::record_parts::{draw_record_button, draw_switch};
use crate::ui::overlays::{BalloonBanner, IDENTIFY_MARGIN, IDENTIFY_PLATE, NoticeButton, NoticeChip, draw_identify};
use crate::ui::popups::{VolumeChipContent, VolumeChipPainter, VolumeChipView};
use crate::ui::ring::{RingFace, RingIcon, RingStage, RingView, draw_quick_ring, ring_form};
use crate::ui::snap_editor::{BandChoice, BaseStill, EDITOR_MINIMUM, EditorLook, EditorScene, EditorTarget, EditorView, draw_snap_editor};
use crate::ui::{LineOffer, PointerEvent, RunChip, RunChipMode, RunChipView, StationState};

type Draw = Box<dyn FnMut(&mut RenderContext<'_>) -> Result<(), RenderError>>;

/// One small surface, drawn filling a window of its size.
pub(super) struct Surface {
    pub(super) name: String,
    pub(super) size: LogicalSize,
    draw: Draw,
}

impl LayerPainter for Surface {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        (self.draw)(context)
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene { layers: Vec::new() }
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}

pub(super) fn surface(name: &str, (width, height): (f32, f32), draw: impl FnMut(&mut RenderContext<'_>) -> Result<(), RenderError> + 'static) -> Surface {
    Surface { name: name.to_owned(), size: LogicalSize { width: width.ceil(), height: height.ceil() }, draw: Box::new(draw) }
}

fn moved(x: f32, y: f32) -> PointerEvent {
    PointerEvent::Moved { position: LogicalPoint { x, y } }
}

fn pressed(x: f32, y: f32) -> PointerEvent {
    PointerEvent::Pressed { position: LogicalPoint { x, y } }
}

/// Every small surface in `palette`, the capture tools' own parts in `tools`,
/// the rings last.
pub(super) fn small_surfaces(device: &RenderDevice, palette: Palette, tools: InstrumentPalette, style: BarStyle) -> Vec<Surface> {
    let mut all = tips(device, palette, style);
    all.extend(notices(device, palette, style));
    all.extend(run_chips(device, palette, style));
    all.extend(captures(device, palette, tools, style));
    all.extend(red_buttons(palette, tools, style));
    all.extend(super::update_surfaces_tests::updates(device, palette, style));
    all.extend(rings(palette, style));
    all
}

fn tips(device: &RenderDevice, palette: Palette, style: BarStyle) -> Vec<Surface> {
    let core = device.text_core().measure_context();
    let measure = |text: &str, style| core.measure_text(text, style).width;
    let room = CARD_MARGIN * 2.0;
    let lines = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
    let card = CardContent { title: Some("Wi-Fi".to_owned()), lines: lines(&["Corridor 5G, connected", "Bluetooth is off"]) }.layout(&measure, 0.0);
    let chord = vec![KeyPart { text: "Ctrl".to_owned(), pointer: None }, KeyPart { text: "Z".to_owned(), pointer: None }];
    let tip = with_chord_row(CardContent { title: None, lines: lines(&["Undo the last mark"]) }.layout(&measure, 0.0), &chord, &measure);
    let mut all = vec![
        surface("card", (card.size.width + room, card.size.height + room), move |context| HoverCardPainter::new(&card, style, &palette).paint_base(context)),
        surface("tip", (tip.size.width + room, tip.size.height + room), move |context| {
            ChordTipPainter { layout: &tip, chord: &chord, style, palette: &palette }.paint_base(context)
        }),
    ];
    for (name, content) in [("volume", VolumeChipContent::Level(64)), ("muted", VolumeChipContent::Unknown), ("no output", VolumeChipContent::NoOutput)] {
        let view = VolumeChipView { content, capped: content == VolumeChipContent::Level(64), style };
        let width = view.width(Catalog::english(), &measure);
        all.push(surface(name, (width, 28.0), move |context| VolumeChipPainter::new(view, &palette, Catalog::english()).paint_base(context)));
    }
    let plate = IDENTIFY_PLATE + IDENTIFY_MARGIN * 2.0;
    all.push(surface("identify", (plate, plate), move |context| draw_identify(context, &palette, style, "2", "DELL U2723QE")));
    all
}

fn notices(device: &RenderDevice, palette: Palette, style: BarStyle) -> Vec<Surface> {
    let core = device.text_core().measure_context();
    let buttons = || vec![NoticeButton { label: "Keep".to_owned(), accent: true }, NoticeButton { label: "Go back".to_owned(), accent: false }];
    let mut all = Vec::new();
    for (name, at, press) in [("notice", 0.0, false), ("notice, hovered", 1.0, false), ("notice, pressed", 1.0, true), ("notice, the other pressed", 2.0, true)] {
        let mut chip = NoticeChip::new("Keep the bar on this screen?".to_owned(), buttons(), style);
        let size = chip.window_size(&core, 800.0);
        let (x, y) = (size.0 - if at == 1.0 { 90.0 } else { 40.0 }, size.1 / 2.0);
        all.push(surface(name, size, move |context| {
            chip.draw(context, &palette)?;
            if at > 0.0 {
                chip.on_pointer(moved(x, y));
                if press {
                    chip.on_pointer(pressed(x, y));
                }
            }
            chip.draw(context, &palette)
        }));
    }
    for (name, flags, hovered) in [("banner", 2, false), ("banner, an error", 3, true)] {
        let words = ("Sync".to_owned(), "Sync paused".to_owned(), "Paused on a metered network until this evening, when it goes on.".to_owned(), "now".to_owned());
        let mut banner = BalloonBanner::new(words, flags, None, style);
        let size = banner.window_size(&core);
        all.push(surface(name, size, move |context| {
            banner.draw(context, &palette)?;
            if hovered {
                banner.on_pointer(moved(344.0, 32.0));
            }
            banner.draw(context, &palette)
        }));
    }
    all
}

fn run_chips(device: &RenderDevice, palette: Palette, style: BarStyle) -> Vec<Surface> {
    let core = device.text_core().measure_context();
    let words = Phrase::verbatim;
    let ended = |failed, offer, swatch, note: Option<&'static str>| RunChipMode::Ended { line: words("Morning setup is done"), failed, offer, swatch, note: note.map(words) };
    let modes = [
        ("run", RunChipMode::Running { line: words("Opening the notes") }, 0.0),
        ("run, paused", RunChipMode::Paused { notice: words("The window did not open"), seconds_left: 24 }, 0.0),
        ("run, a failure", ended(true, Some(LineOffer::Undo), None, None), 60.0),
        ("run, a colour", ended(false, None, Some((40, 120, 220)), Some("Copied as #2878DC")), 24.0),
    ];
    let shown = modes.into_iter().map(|(name, mode, from_right)| {
        let stations = vec![StationState::Done, StationState::Running, StationState::Failed, StationState::Pending];
        let mut chip = RunChip::default();
        chip.set_view(Some(RunChipView { name: words("Morning setup"), stations, step: 2, mode, pulsing: false }), style, Catalog::english());
        let size = chip.window_size(&core, 900.0);
        surface(name, size, move |context| {
            chip.draw(context, &palette)?;
            chip.on_pointer(moved(size.0 - 8.0 - from_right, size.1 / 2.0));
            chip.draw(context, &palette)
        })
    });
    shown.collect()
}

fn captures(device: &RenderDevice, palette: Palette, tools: InstrumentPalette, style: BarStyle) -> Vec<Surface> {
    let core = device.text_core().measure_context();
    let catalog = Catalog::english();
    let measure = |text: &str, style| core.measure_text(text, style).width;
    let mut all = Vec::new();
    let card = ChipFace::Card {
        thumbnail: None,
        title: "Copied".to_owned(),
        detail: "1280 x 720".to_owned(),
        actions: vec![(ChipAction::Edit, "Edit".to_owned()), (ChipAction::ShowInFolder, "Show in folder".to_owned())],
    };
    let line = ChipFace::Line { mark: NoteMark::Letters, text: "No text found here".to_owned(), action: None };
    for (name, face) in [("capture", card), ("capture, a note", line)] {
        let size = chip_size(&core, &face, 900.0);
        let mut chip = CaptureChip::default();
        all.push(surface(name, (size.width, size.height), move |context| chip.draw(context, (&palette, style), &face, &mut |_, _, _, _| Ok(()))));
    }
    let tracks = Tracks { microphone: true, system_sound: true };
    let muted = Tracks { microphone: true, system_sound: false };
    let recording = |paused| RecordBarFace::Recording { time: "00:42".to_owned(), size: "12 MB".to_owned(), paused, tracks, muted };
    for (name, face, hovered) in [
        ("record", recording(false), true),
        ("record, paused", recording(true), false),
        ("record, the countdown", RecordBarFace::Countdown { seconds: 3 }, false),
        ("record, thrown away", RecordBarFace::Confirm { armed: true }, false),
    ] {
        let size = record_bar_size(&face, catalog, &measure);
        let mut bar = RecordBar::default();
        all.push(surface(name, (size.width, size.height), move |context| {
            bar.draw(context, (&palette, style), &face, catalog)?;
            if hovered {
                bar.on_pointer(moved(size.width - 40.0, size.height / 2.0));
            }
            bar.draw(context, (&palette, style), &face, catalog)
        }));
    }
    all.push(surface("switches", (300.0, 90.0), move |context| {
        context.fill_rect(LogicalRect { left: 0.0, top: 0.0, right: 300.0, bottom: 90.0 }, palette.raised_bottom)?;
        let row = |left: f32, top: f32, width: f32| LogicalRect { left, top, right: left + width, bottom: top + 28.0 };
        let look = PressLook::default();
        draw_switch(context, (&palette, style), row(10.0, 10.0, 130.0), (&MAGNET, "Cursor", "On", true), look)?;
        draw_switch(context, (&palette, style), row(150.0, 10.0, 130.0), (&MAGNET, "Cursor", "Off", false), look)?;
        draw_record_button(context, (&palette, style), row(10.0, 50.0, 110.0), ("Record", None), PressLook { pressed: true, ..look })?;
        draw_record_button(context, (&palette, style), row(150.0, 50.0, 110.0), ("Record", None), PressLook { hovered: true, ..look })
    }));
    all.push(surface("readout", (240.0, 60.0), move |context| {
        let run = |text: &str, strong, ink| ReadoutRun { text: text.to_owned(), strong, ink };
        let lines = vec![
            vec![run("324", true, tools.text_primary), run(" px", false, tools.text_secondary)],
            vec![run("216 at 150%", false, tools.text_tertiary)],
        ];
        draw_readout(context, (&tools, style), &lines, LogicalPoint { x: 8.0, y: 8.0 }).map(|_| ())
    }));
    all.push(surface("pick", (760.0, 300.0), move |context| {
        let bounds = VirtualRect { left: 0, top: 0, right: 760, bottom: 300 };
        let at = VirtualPoint { x: 40, y: 110 };
        let loupe = LoupeShown {
            centre: at,
            sampled: VirtualRect { left: at.x, top: at.y, right: at.x + 1, bottom: at.y + 1 },
            zoom: Zoom::nearest(12),
            colour: Some((Pixel { red: 40, green: 120, blue: 220 }, "#2878DC")),
            pulse: false,
            avoid: None,
        };
        let screen = PickScreen { bounds, loupe: Some(loupe), work_area: Some(bounds), phase: BarPhase::Shown, last_pick: Some(((40, 120, 220), "#2878DC")), frame_lit: false };
        let mut bar = BarState::default();
        let mut painter = PickPainter { bar: &mut bar, screen, palette: &palette, instrument: &tools, style, catalog, frame: &mut |_, _, _, _| Ok(()) };
        painter.paint_base(context)?;
        for layer in painter.scene().layers {
            painter.paint_layer(layer.key, context)?;
        }
        Ok(())
    }));
    all
}

/// The button that ends something and the editor's Discard, at rest, hovered
/// and pressed.
fn red_buttons(palette: Palette, tools: InstrumentPalette, style: BarStyle) -> Vec<Surface> {
    let states = [("at rest", false, false), ("hovered", true, false), ("pressed", true, true)];
    let mut all = vec![surface("red buttons", (340.0, 48.0), move |context| {
        context.fill_rect(LogicalRect { left: 0.0, top: 0.0, right: 340.0, bottom: 48.0 }, palette.surface_raised)?;
        for (index, (_, hovered, pressed)) in states.into_iter().enumerate() {
            let left = 10.0 + 110.0 * index as f32;
            let bounds = LogicalRect { left, top: 10.0, right: left + 100.0, bottom: 38.0 };
            let state = ButtonState { hovered, pressed, ..ButtonState::default() };
            draw_button(context, &palette, style, bounds, "Delete files", ButtonKind::Critical, state)?;
        }
        Ok(())
    })];
    for (name, hovered, pressed) in states {
        let mut view = EditorView::restored(&EditorState::default(), (800, 450), 96, true);
        view.ask_close();
        let discard = Some(EditorTarget::Band(BandChoice::Discard));
        if hovered {
            view.hover(discard);
        }
        if pressed {
            view.press(discard);
        }
        let document = Document::new(800, 450).expect("a document");
        all.push(surface(&format!("the editor's close, {name}"), (EDITOR_MINIMUM.width, EDITOR_MINIMUM.height), move |context| {
            // The window is cleared to its base before the editor draws.
            context.fill_rect(LogicalRect { left: 0.0, top: 0.0, right: EDITOR_MINIMUM.width, bottom: EDITOR_MINIMUM.height }, palette.surface_base)?;
            let look = EditorLook { palette: &palette, instrument: &tools, style, catalog: Catalog::english() };
            let scene = EditorScene { document: &document, base: BaseStill { key: 1, size: (800, 450), bgra: &[], scale: 1.0 } };
            draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM, &scene)
        }));
    }
    all
}

fn rings(palette: Palette, style: BarStyle) -> Vec<Surface> {
    let face = |name: &str, why: Option<&str>, opens| {
        Some(RingFace { name: name.to_owned(), icon: RingIcon::Glyph(if opens { &SEQUENCE } else { &LOCK }), why: why.map(str::to_owned), tip_why: None, opens })
    };
    let mut all = Vec::new();
    for (shape, wide) in [(RingShape::Comb, 460.0), (RingShape::Signposts, 760.0)] {
        for (state, aim, focus, numbers) in [("at rest", None, Some(1), true), ("aimed", Some(Aim::Slot(0)), None, false), ("cancelled", Some(Aim::Hub), None, false)] {
            let faces = vec![
                face("Morning setup", None, false),
                face("Capture an area", None, false),
                face("Blender", Some("Not installed"), false),
                None,
                face("Captures and films", None, true),
                face("Notes", None, false),
            ];
            let layout = ring_form(shape, &faces, &[]).layout(None, faces.len(), 0.0);
            all.push(surface(&format!("ring, {shape:?}, {state}"), (wide, 480.0), move |context| {
                let view = RingView { faces: &faces, layout: &layout, aim, focus, numbers, first: None, centre_words: Some("Capture"), only: None };
                let stage = RingStage { centre: LogicalPoint { x: wide / 2.0, y: 200.0 }, size: 1.0, screen: LogicalSize { width: wide, height: 480.0 } };
                draw_quick_ring(context, &palette, style, Catalog::english(), &view, stage)
            }));
        }
    }
    all
}
