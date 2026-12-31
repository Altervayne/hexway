//! The page drawn off screen at 100 % and 150 %, in both themes and both
//! languages: every part keeps to its card, or to the sheet, at the window's
//! least, default and wide sizes, and no part covers another.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::RingPart;
use super::in_sheet;
use super::sample_tests::{FULL, ring_model_in};
use crate::config::{BarStyle, RingEditor, store_from_text};
use crate::locale::Catalog;
use crate::render::theme::{AccentChoice, AccentPreset, Ground, Palette, SurfaceChoice, SurfaceFamily, ThemeChoice};
use crate::render::{LayerPainter, LogicalRect, LogicalSize, RenderDevice};
use crate::ui::settings::pages::Page;
use crate::ui::settings::target::Target;
use crate::ui::settings::test_model::model;
use crate::ui::settings::{SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE, SettingsPainter, SettingsView};

/// What is on screen: nothing in the ring, its items, a second ring, or the
/// sheet over either.
const SCENES: [&str; 9] = ["first-use", "items", "second", "add", "name", "gaps", "list", "list-gaps", "list-second"];

const GAPS: &str = "[ring_item.a]\nslot = 1\nname = A very long name for the ring of captures\n[ring_item.b]\nslot = 3\n\
    target = app:Contoso.Teams\nlabel = Microsoft Teams (work) - Contoso tenant\n[ring_item.z]\nslot = 4\ntarget = later:x\n";

fn view(scene: &str, style: BarStyle, catalog: &'static Catalog, size: LogicalSize) -> SettingsView {
    let text = match scene {
        "first-use" => "",
        "gaps" | "list-gaps" => GAPS,
        _ => FULL,
    };
    let mut model = model();
    model.ring = ring_model_in(&store_from_text(text), catalog);
    if matches!(scene, "add" | "name") {
        model.ring.lines[2] = None;
    }
    if scene.starts_with("list") {
        model.settings.ring.editor = RingEditor::List;
    }
    if scene.ends_with("gaps") {
        let line = model.ring.lines[2].as_mut().expect("an app");
        line.face.why = Some("Not installed".to_owned());
    }
    let mut view = SettingsView::new(model, style, catalog);
    view.set_size(size);
    view.go_to(Page::QuickRing);
    let parts: &[RingPart] = match scene {
        "second" | "list-second" => &[RingPart::Slot(0)],
        "add" => &[RingPart::Add],
        "name" => &[RingPart::Add, RingPart::Second],
        _ => &[],
    };
    for part in parts {
        view.activate(Target::Ring(*part), Instant::now());
        if *part == RingPart::Add {
            view.set_ring_offers(ring_model_in(&store_from_text(text), catalog).offers);
        }
    }
    view
}

fn palette(ground: Ground) -> Palette {
    let accent = AccentChoice::Preset(AccentPreset::Corridor);
    let surfaces = SurfaceChoice::Family(SurfaceFamily::default_on(ground));
    Palette::resolve(&ThemeChoice { ground, surfaces, ..ThemeChoice::with_accent(accent) }).0
}

/// Parts drawn one over the other on purpose: the ring's cells with their
/// crosses and pluses, and a line with its own buttons.
fn layered(one: Target, other: Target) -> bool {
    let part = |target| match target {
        Target::Ring(RingPart::Slot(_) | RingPart::BackCell) => Some(0),
        Target::Ring(RingPart::Shut(_) | RingPart::Gap(_) | RingPart::Edit(_) | RingPart::Remove(_)) => Some(1),
        _ => None,
    };
    matches!((part(one), part(other)), (Some(a), Some(b)) if a == 0 || b == 0)
}

#[test]
fn every_part_keeps_to_its_card_or_the_sheet_and_covers_no_other() {
    let device = RenderDevice::new().expect("a render device");
    let wide = LogicalSize { width: 1900.0, height: 1000.0 };
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for (scene, size) in SCENES.iter().flat_map(|scene| [SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE, wide].map(|size| (*scene, size))) {
            let mut view = view(scene, BarStyle::Premium, catalog, size);
            let colours = palette(Ground::Dark);
            let painted = device.draw_pixels(960, 96, |context| SettingsPainter { view: &mut view, palette: &colours }.paint_base(context));
            painted.expect("drawn");
            let regions = view.regions();
            let sheet = view.hits.iter().find(|(_, target)| *target == Target::Ring(RingPart::Sheet)).map(|(bounds, _)| *bounds);
            let parts: Vec<(LogicalRect, Target)> = view
                .hits
                .iter()
                .filter(|(_, target)| in_sheet(*target) || matches!(target, Target::Ring(_)))
                .filter(|(_, target)| *target != Target::Ring(RingPart::Sheet))
                .copied()
                .collect();
            assert!(!parts.is_empty(), "{scene}");
            let room = sheet.unwrap_or(LogicalRect {
                left: regions.column_left,
                right: regions.column_left + regions.column_width,
                top: f32::MIN,
                bottom: f32::MAX,
            });
            for (at, (part, target)) in parts.iter().enumerate() {
                let inside = room.left <= part.left && part.right <= room.right && room.top <= part.top && part.bottom <= room.bottom;
                assert!(inside, "{tag} {scene} {target:?} {part:?} in {room:?}");
                for (other, covered) in &parts[at + 1..] {
                    let apart = part.right <= other.left || other.right <= part.left || part.bottom <= other.top || other.bottom <= part.top;
                    assert!(apart || layered(*target, *covered), "{tag} {scene} {target:?} and {covered:?}");
                }
            }
        }
    }
}

#[test]
fn the_page_draws_in_both_themes_styles_and_languages_at_both_scales() {
    let device = RenderDevice::new().expect("a render device");
    for (tag, dpi) in [("en", 96), ("en", 144), ("fr", 96), ("fr", 144)] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for (ground, style) in [(Ground::Dark, BarStyle::Premium), (Ground::Light, BarStyle::Premium), (Ground::Dark, BarStyle::Console)] {
            let colours = palette(ground);
            for scene in SCENES {
                let size = LogicalSize { width: SETTINGS_SIZE.width, height: 1000.0 };
                let mut view = view(scene, style, catalog, size);
                let pixels = (size.width as u32 * dpi / 96, size.height as u32 * dpi / 96);
                let drawn = device.draw_pixels_at(pixels, dpi, |context| SettingsPainter { view: &mut view, palette: &colours }.paint_base(context));
                let drawn = drawn.expect("drawn");
                assert!(drawn.bytes().chunks_exact(4).any(|pixel| pixel != &drawn.bytes()[..4]), "{scene}");
            }
        }
    }
}
