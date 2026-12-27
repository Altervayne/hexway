//! The ring and the small surfaces in every material: every text is read
//! where it stands, over anything, and pictures of them all to be looked at.

// Submodules.
mod surfaces_tests;
mod update_surfaces_tests;

// -- Crate Imports --
use self::surfaces_tests::{Surface, small_surfaces};
use super::bar::{png, wallpaper};
use super::glass_frame_tests::{Frame, every_glass, faint_texts, sheet};
use crate::config::BarStyle;
use crate::render::theme::InstrumentPalette;
use crate::render::{LayerPainter, RenderDevice};

/// Every surface in every material, on both grounds.
fn on_every_glass(device: &RenderDevice, mut each: impl FnMut(&str, Vec<Surface>, crate::render::Color)) {
    let glass = every_glass();
    for (name, panel) in &glass {
        let dark = name.replace("light", "dark");
        let tools = &glass.iter().find(|(name, _)| *name == dark).expect("its dark ground").1.opaque;
        let palette = panel.opaque;
        each(name, small_surfaces(device, palette, InstrumentPalette::new(*tools), BarStyle::Premium), palette.text_disabled);
    }
}

#[test]
fn every_text_of_the_ring_and_the_small_surfaces_is_read_in_every_material() {
    let device = RenderDevice::new().expect("a render device");
    let mut faint = Vec::new();
    on_every_glass(&device, |name, surfaces, dimmed| {
        for mut surface in surfaces {
            for dpi in [96, 144] {
                let size = surface.size;
                let texts = faint_texts(&device, &mut surface, size, dpi, dimmed);
                faint.extend(texts.into_iter().map(|text| format!("{name}, {} at {dpi}: {text}", surface.name)));
            }
        }
    });
    assert!(faint.is_empty(), "{} faint:\n{}", faint.len(), faint.join("\n"));
}

/// Writes them all in every material on both grounds into the folder
/// `HEXWAY_PICTURES` names.
#[test]
#[ignore = "writes pictures"]
fn the_ring_and_the_small_surfaces_are_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    on_every_glass(&device, |name, mut surfaces, _| {
        let rings = surfaces.split_off(surfaces.iter().position(|surface| surface.name.starts_with("ring")).expect("the rings"));
        for (kind, group) in [("small", surfaces), ("ring", rings)] {
            for (part, some) in group.into_iter().collect::<Vec<_>>().chunks_mut(4).enumerate() {
                let frames: Vec<Frame> = some.iter_mut().map(|surface| {
                    let size = surface.size;
                    Frame::of(&device, surface as &mut dyn LayerPainter, size, 144)
                }).collect();
                let (rows, width, height) = sheet(&frames, wallpaper);
                std::fs::write(folder.join(format!("{kind}-{part}-{name}.png")), png(&rows, width, height)).expect("written");
            }
        }
    });
}
