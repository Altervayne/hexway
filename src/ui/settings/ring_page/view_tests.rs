//! The card's two views and its keys over a real settings file, and pictures
//! of both, written where `HEXWAY_PICTURES` names a folder.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::RingPart;
use super::sample_tests::{Desk, ring_model_in};
use crate::config::{
    BarStyle, ConfigFile, Module, ModuleSet, MouseChord, MouseClick, RingEditor, SideButton, reload_config_file, store_from_text,
};
use crate::locale::Catalog;
use crate::render::theme::{AccentChoice, AccentPreset, Ground, Palette, SurfaceChoice, SurfaceFamily, ThemeChoice};
use crate::render::{LayerPainter, LogicalPoint, LogicalSize, RenderDevice};
use crate::ring::Shape;
use crate::ui::bar::png;
use crate::ui::{ModuleLogo, QuickAction, action_logo};
use crate::ui::settings::pages::Page;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use crate::ui::settings::{SettingsPainter, SettingsView};
use crate::ui::start::{StartButton, StartKey, StartModifiers, StartPointerEvent};

const ALT: StartModifiers = StartModifiers { alt: true, shift: false, control: false };

const GAPS: &str = "[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_item.b]\nslot = 3\ntarget = builtin:terminal\n";

fn focused(desk: &Desk) -> RingPart {
    match desk.view.focus {
        Some(Target::Ring(part)) => part,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_ring_is_one_stop_its_slots_walked_moved_and_closed_by_key() {
    let mut desk = Desk::new(GAPS);
    desk.view.show_ring_items();
    desk.draw();
    desk.key_with(StartKey::Tab, StartModifiers { shift: true, ..StartModifiers::default() });
    assert_eq!(focused(&desk), RingPart::Slot(0), "one stop, however many slots");
    desk.key(StartKey::Left);
    assert_eq!(focused(&desk), RingPart::Slot(2), "round");
    desk.type_text("2");
    assert_eq!(focused(&desk), RingPart::Slot(1));
    desk.key(StartKey::Delete);
    assert_eq!(desk.names(), ["Lock", "Terminal"], "a free slot closes");
    desk.type_text("1");
    desk.key_with(StartKey::Right, ALT);
    assert_eq!((desk.names(), focused(&desk)), (vec!["Terminal".to_owned(), "Lock".to_owned()], RingPart::Slot(1)));
    desk.key(StartKey::Delete);
    assert_eq!(desk.names(), ["Terminal", "-"], "a removed item leaves its slot");
    desk.key(StartKey::Enter);
    assert!(desk.view.ring_sheet_open());
    desk.press(RingPart::Offer(5));
    assert_eq!(desk.names(), ["Terminal", "Calculator"]);
    desk.key(StartKey::Insert);
    desk.press(RingPart::Offer(3));
    assert_eq!(desk.names(), ["Terminal", "Calculator", "Lock"], "Insert adds after the item");
}

#[test]
fn a_gap_adds_between_and_the_strip_acts_on_the_chosen_item() {
    let mut desk = Desk::new("[ring_item.a]\nslot = 1\ntarget = builtin:lock\n[ring_item.b]\nslot = 2\nname = More\n");
    desk.press(RingPart::Gap(1));
    desk.press(RingPart::Offer(5));
    assert_eq!(desk.names(), ["Lock", "Calculator", "More"]);
    desk.view.focus_ring(RingPart::Slot(0));
    desk.draw();
    desk.press(RingPart::Into(Some(2)));
    assert_eq!(desk.names(), ["-", "Calculator", "More"]);
    desk.press(RingPart::Slot(2));
    desk.press(RingPart::Slot(0));
    desk.press(RingPart::Out);
    desk.press(RingPart::Back);
    assert_eq!(desk.names(), ["Lock", "Calculator", "More"]);
    desk.view.focus_ring(RingPart::Slot(1));
    desk.draw();
    desk.press(RingPart::Drop);
    assert_eq!(desk.names(), ["Lock", "-", "More"]);
}

#[test]
fn the_view_is_kept_in_the_file_undone_and_locked_by_config() {
    let mut desk = Desk::new(GAPS);
    assert_eq!(desk.view.model.settings.ring.editor, RingEditor::Ring);
    desk.press(RingPart::View(1));
    assert!(desk.file().contains(&"editor = list".to_owned()));
    assert!(desk.shows(RingPart::Remove(0)) && !desk.shows(RingPart::Gap(1)));
    desk.key(StartKey::Undo);
    assert_eq!(desk.view.model.settings.ring.editor, RingEditor::Ring);
    let config: ConfigFile = reload_config_file(Some(b"[quick_ring]\neditor = list\n")).expect("read");
    let desk = Desk::with_config(GAPS, config);
    assert!(desk.shows(RingPart::Remove(0)), "config.ini's view");
    assert!(!desk.shows(RingPart::View(0)) && !desk.shows(RingPart::View(1)));
}

#[test]
fn an_item_that_starts_a_module_wears_its_logo() {
    let worn = |action, not_added| action_logo(action, not_added);
    let none = ModuleSet::NONE;
    assert_eq!(worn(QuickAction::PickColour, ModuleSet::ALL), Some(ModuleLogo::of(Module::Hexpick)), "added or not");
    assert_eq!(worn(QuickAction::Snip, none), Some(ModuleLogo::of(Module::Hexsnap)));
    assert_eq!(worn(QuickAction::Snip, none.with(Module::Hexsnap)), None, "without it Windows' own opens");
    assert_eq!(worn(QuickAction::ClipboardHistory, none), Some(ModuleLogo::of(Module::Hexboard)));
    assert_eq!(worn(QuickAction::Lock, none), None);
}

/// Every kind of module action, two slots free, and a second ring.
const SHOWN: &str = "[quick_ring]\nslots = 8\n[ring_item.a]\nslot = 1\nname = Capture\n[ring_inner.a.r]\nslot = 1\n\
    target = builtin:snip_region\n[ring_inner.a.w]\nslot = 2\ntarget = builtin:snip_window\n[ring_inner.a.v]\nslot = 3\n\
    target = builtin:snip_video\n[ring_item.b]\nslot = 2\ntarget = builtin:snip\n[ring_item.c]\nslot = 3\n\
    target = builtin:pick_colour\n[ring_item.d]\nslot = 4\ntarget = builtin:measure\n[ring_item.e]\nslot = 5\n\
    target = builtin:clipboard_history\n[ring_item.f]\nslot = 7\ntarget = builtin:lock\n";

struct Scene {
    name: &'static str,
    list: bool,
    shape: Shape,
    style: BarStyle,
    ground: Ground,
    width: f32,
    tag: &'static str,
    state: &'static str,
}

fn pointer(view: &mut SettingsView, event: StartPointerEvent) {
    let _ = view.on_pointer(event, Instant::now());
}

fn draw(device: &RenderDevice, view: &mut SettingsView, colours: &Palette, size: LogicalSize) -> Vec<u8> {
    let pixels = (size.width as u32, size.height as u32);
    let drawn = device.draw_pixels_at(pixels, 96, |context| SettingsPainter { view, palette: colours }.paint_base(context));
    drawn.expect("drawn").bytes().to_vec()
}

fn picture(device: &RenderDevice, scene: &Scene) -> (Vec<u8>, LogicalSize) {
    let catalog = Catalog::bundled(scene.tag).expect("bundled");
    let text = if scene.state == "empty" { "" } else { SHOWN };
    let mut shown = model();
    shown.ring = ring_model_in(&store_from_text(text), catalog);
    shown.settings.ring.shape = scene.shape;
    shown.settings.ring.editor = if scene.list { RingEditor::List } else { RingEditor::Ring };
    let rows = scene.state == "rows";
    if rows {
        shown.settings.ring.side_button = SideButton::Back;
        shown.settings.ring.mouse_click = MouseClick::On(MouseChord::ALT_RIGHT);
    }
    let size = LogicalSize { width: scene.width, height: if rows { 1600.0 } else { 1100.0 } };
    let mut view = SettingsView::new(shown, scene.style, catalog);
    view.set_size(size);
    view.go_to(Page::QuickRing);
    let accent = AccentChoice::Preset(AccentPreset::Corridor);
    let surfaces = SurfaceChoice::Family(SurfaceFamily::default_on(scene.ground));
    let colours = Palette::resolve(&ThemeChoice { ground: scene.ground, surfaces, ..ThemeChoice::with_accent(accent) }).0;
    draw(device, &mut view, &colours, size);
    let act = |view: &mut SettingsView, part| {
        view.activate(Target::Ring(part), Instant::now());
    };
    match scene.state {
        "chosen" => view.focus_ring(RingPart::Slot(2)),
        "focus" => {
            view.focus_ring(RingPart::Slot(5));
            view.focus_visible = true;
        }
        "second" => act(&mut view, RingPart::Slot(0)),
        "between" => {
            act(&mut view, RingPart::Gap(2));
            view.set_ring_offers(ring_model_in(&store_from_text(text), catalog).offers);
        }
        "swap" | "gap" | "strip" => {
            let at = |view: &SettingsView, part| {
                let (bounds, _) = *view.hits.iter().find(|(_, target)| *target == Target::Ring(part)).expect("drawn");
                LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 }
            };
            let from = at(&view, RingPart::Slot(2));
            let to = match scene.state {
                "swap" => at(&view, RingPart::Slot(6)),
                "gap" if scene.list => {
                    let line = view.ring_input.map.lines[6];
                    LogicalPoint { x: line.left + 80.0, y: line.top + 3.0 }
                }
                "gap" => at(&view, RingPart::Gap(1)),
                _ => {
                    let strip = view.ring_input.map.strip.expect("drawn");
                    LogicalPoint { x: strip.left + 30.0, y: strip.top + 10.0 }
                }
            };
            let (button, modifiers) = (StartButton::Primary, StartModifiers::default());
            pointer(&mut view, StartPointerEvent::Pressed { position: from, button, modifiers, touch: false });
            pointer(&mut view, StartPointerEvent::Moved { position: LogicalPoint { x: from.x + 9.0, y: from.y } });
            pointer(&mut view, StartPointerEvent::Moved { position: to });
        }
        _ => {}
    }
    (draw(device, &mut view, &colours, size), size)
}

#[test]
fn both_views_draw_in_both_themes_styles_and_shapes_at_the_least_width_and_in_french() {
    let device = RenderDevice::new().expect("a render device");
    let folder = std::env::var("HEXWAY_PICTURES").ok().map(std::path::PathBuf::from);
    use BarStyle::{Console, Premium};
    use Ground::{Dark, Light};
    use Shape::{Comb, Signposts};
    let scene = |name, list, shape, style, ground, width, tag, state| Scene { name, list, shape, style, ground, width, tag, state };
    let scenes = [
        scene("ring-comb-dark", false, Comb, Premium, Dark, 960.0, "en", "chosen"),
        scene("ring-comb-light", false, Comb, Premium, Light, 960.0, "en", ""),
        scene("ring-comb-console", false, Comb, Console, Dark, 960.0, "en", "focus"),
        scene("ring-signs-dark", false, Signposts, Premium, Dark, 960.0, "en", "chosen"),
        scene("ring-signs-console-light", false, Signposts, Console, Light, 960.0, "en", ""),
        scene("ring-comb-720-fr", false, Comb, Premium, Dark, 720.0, "fr", "chosen"),
        scene("ring-signs-720-fr", false, Signposts, Premium, Light, 720.0, "fr", ""),
        scene("ring-swap", false, Comb, Premium, Dark, 960.0, "en", "swap"),
        scene("ring-gap", false, Comb, Premium, Light, 960.0, "en", "gap"),
        scene("ring-strip", false, Comb, Console, Dark, 960.0, "en", "strip"),
        scene("ring-second", false, Comb, Premium, Dark, 960.0, "en", "second"),
        scene("ring-empty", false, Comb, Premium, Dark, 960.0, "en", "empty"),
        scene("ring-between-sheet", false, Comb, Premium, Dark, 960.0, "en", "between"),
        scene("list-comb-dark", true, Comb, Premium, Dark, 960.0, "en", "chosen"),
        scene("list-signs-light", true, Signposts, Premium, Light, 960.0, "en", ""),
        scene("list-console-light", true, Comb, Console, Light, 960.0, "en", "gap"),
        scene("list-720-fr", true, Comb, Premium, Dark, 720.0, "fr", "chosen"),
        scene("list-960-fr", true, Comb, Console, Dark, 960.0, "fr", "chosen"),
        scene("page-click-rows-960", false, Comb, Premium, Dark, 960.0, "en", "rows"),
        scene("page-click-rows-720-fr", false, Comb, Premium, Dark, 720.0, "fr", "rows"),
    ];
    for scene in &scenes {
        let (pixels, size) = picture(&device, scene);
        assert!(pixels.chunks_exact(4).any(|pixel| pixel != &pixels[..4]), "{}", scene.name);
        if let Some(folder) = &folder {
            let rows: Vec<u8> = pixels.chunks_exact(4).flat_map(|pixel| [pixel[2], pixel[1], pixel[0]]).collect();
            let file = folder.join(format!("{}.png", scene.name));
            std::fs::write(file, png(&rows, size.width as u32, size.height as u32)).expect("written");
        }
    }
}
