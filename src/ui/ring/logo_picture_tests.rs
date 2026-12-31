//! The ring that opens, its modules' actions wearing their logos, on both
//! shapes: the first ring, and a second one of three Hexsnap actions.

// -- Crate Imports --
use super::draw_tests::face;
use super::draw::draw_ring;
use super::signposts::ring_form;
use super::words::{action_logo, ring_back};
use super::{RingFace, RingIcon, RingStage, RingView};
use crate::render::{LogicalPoint, LogicalSize};
use crate::config::{BarStyle, ModuleSet};
use crate::locale::{Catalog, TextKey};
use crate::render::RenderDevice;
use crate::render::theme::Palette;
use crate::ring::Shape;
use crate::ui::QuickAction;
use crate::ui::bar::{png, wallpaper};

const SIDE: (u32, u32) = (640, 480);

fn item(name: &str, action: QuickAction) -> Option<RingFace> {
    let mut shown = face(name, None);
    if let Some(logo) = action_logo(action, ModuleSet::NONE) {
        shown.icon = RingIcon::Logo(logo);
    }
    Some(shown)
}

/// Written into the folder `HEXWAY_PICTURES` names, where it names one.
#[test]
fn the_live_ring_draws_module_logos_on_both_shapes() {
    let folder = std::env::var("HEXWAY_PICTURES").ok().map(std::path::PathBuf::from);
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let name = |key: TextKey| catalog.text(key).to_owned();
        let first = [
            item(&name(TextKey::new("builtin.snip")), QuickAction::Snip),
            item(&name(TextKey::new("builtin.pick_colour")), QuickAction::PickColour),
            item(&name(TextKey::new("builtin.measure")), QuickAction::Measure),
            item(&name(TextKey::new("builtin.clipboard_history")), QuickAction::ClipboardHistory),
            item(&name(TextKey::new("builtin.lock")), QuickAction::Lock),
            item(&name(TextKey::new("builtin.file_explorer")), QuickAction::FileExplorer),
        ];
        let second = [
            Some(ring_back(catalog)),
            item(&name(TextKey::new("builtin.snip_region")), QuickAction::SnipRegion),
            item(&name(TextKey::new("builtin.snip_window")), QuickAction::SnipWindow),
            item(&name(TextKey::new("builtin.snip_video")), QuickAction::SnipVideo),
        ];
        for (shape, look) in [(Shape::Comb, "comb"), (Shape::Signposts, "signposts")] {
            let form = ring_form(shape, &first, &[second.to_vec()]);
            for (faces, layout, which) in [
                (&first[..], form.layout(None, first.len(), 0.0), "first"),
                (&second[..], form.layout(Some(0), second.len(), 180.0), "second"),
            ] {
                let view = RingView { faces, layout: &layout, aim: None, focus: None, numbers: false, first: None, centre_words: None, only: None };
                let stage = RingStage {
                    centre: LogicalPoint { x: 320.0, y: 240.0 },
                    size: 1.0,
                    screen: LogicalSize { width: 640.0, height: 480.0 },
                };
                let drawn = device.draw_pixels_at(SIDE, 96, |context| draw_ring(context, &Palette::CORRIDOR, BarStyle::Premium, catalog, &view, stage));
                let frame = drawn.expect("drawn").bytes().to_vec();
                assert!(frame.chunks_exact(4).any(|pixel| pixel[3] > 0), "{tag} {look} {which}");
                let Some(folder) = &folder else {
                    continue;
                };
                let mut rows = Vec::new();
                for (at, own) in frame.chunks_exact(4).enumerate() {
                    let (x, y) = ((at as u32 % SIDE.0) as f32, (at as u32 / SIDE.0) as f32);
                    let under = wallpaper(x / SIDE.0 as f32, y / SIDE.1 as f32);
                    let through = 1.0 - f32::from(own[3]) / 255.0;
                    rows.extend([2, 1, 0].map(|channel: usize| (f32::from(own[channel]) + under[2 - channel] * through).round().min(255.0) as u8));
                }
                let file = folder.join(format!("live-ring-{look}-{which}-{tag}.png"));
                std::fs::write(file, png(&rows, SIDE.0, SIDE.1)).expect("written");
            }
        }
    }
}
