//! Start with a tile, a folder's tile and side panel items whose modules are
//! not added, beside the same kinds that run, written as pictures.

// -- Crate Imports --
use super::drag::drag_harness::Harness;
use super::glass_tests::sample_tests::whole;
use super::{Start, StartPointerEvent};
use crate::config::{BarStyle, Module, ModuleSet};
use crate::render::theme::Palette;
use crate::render::{LogicalPoint, RenderDevice};
use crate::ui::bar::{png, wallpaper};
use crate::ui::glass_frame_tests::{Frame, every_glass, sheet};
use crate::ui::start::commands::{SideSlot, SideTarget};
use crate::ui::widget::QuickAction;

const PAGE: &str = "[page.p1]\norder = 1\nname = Work\n\
    [tile.small]\nparent = page.p1\norder = 1\ncol = 0\nrow = 0\nsize = small\ntarget = builtin:pick_colour\nlabel = Pick colour\n\
    [tile.medium]\nparent = page.p1\norder = 2\ncol = 2\nrow = 0\nsize = medium\ntarget = builtin:pick_colour\nlabel = Pick colour\n\
    [tile.runs]\nparent = page.p1\norder = 3\ncol = 4\nrow = 0\nsize = medium\ntarget = builtin:measure\nlabel = Measure\n\
    [tile.wide]\nparent = page.p1\norder = 4\ncol = 0\nrow = 2\nsize = wide\ntarget = builtin:pick_colour\nlabel = Pick colour\n\
    [tile.wide_runs]\nparent = page.p1\norder = 5\ncol = 4\nrow = 2\nsize = wide\ntarget = builtin:measure\nlabel = Measure\n\
    [tile.large]\nparent = page.p1\norder = 6\ncol = 0\nrow = 4\nsize = large\ntarget = builtin:pick_colour\nlabel = Pick colour\n";

fn start(style: BarStyle) -> Start {
    let mut start = Harness::new(PAGE, false).start;
    start.style = style;
    let action = |label: &str, action| SideTarget::Action { label: label.to_owned(), action };
    let (pick, measure) = (action("Pick colour", QuickAction::PickColour), action("Measure", QuickAction::Measure));
    start.runs.commands.side =
        vec![SideSlot::Action(pick.clone()), SideSlot::Action(measure.clone()), SideSlot::Divider, SideSlot::Icons(vec![pick, measure])];
    start.runs.commands.not_added = ModuleSet::NONE.with(Module::Hexpick);
    start
}

/// Writes them in Premium, Console and frosted glass on both grounds into
/// the folder `HEXWAY_PICTURES` names.
#[test]
#[ignore = "writes pictures"]
fn what_waits_for_a_module_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    let write = |name: &str, frame: Frame| {
        let (rows, width, height) = sheet(&[frame], wallpaper);
        std::fs::write(folder.join(format!("start-not-added-{name}.png")), png(&rows, width, height)).expect("written");
    };
    for (ground, palette) in [("dark", Palette::CORRIDOR), ("light", Palette::CORRIDOR_LIGHT)] {
        for (name, style) in [("premium", BarStyle::Premium), ("console", BarStyle::Console)] {
            let mut start = start(style);
            whole(&device, &mut start, &palette, None, 144);
            start.on_pointer(StartPointerEvent::Moved { position: LogicalPoint { x: 1.0, y: 1.0 } });
            write(&format!("{name}-{ground}"), whole(&device, &mut start, &palette, None, 144));
        }
    }
    for (name, glass) in every_glass().into_iter().filter(|(name, _)| name.starts_with("frosted")) {
        let mut start = start(BarStyle::Premium);
        whole(&device, &mut start, &glass.opaque, Some(&glass), 144);
        write(&name, whole(&device, &mut start, &glass.opaque, Some(&glass), 144));
    }
}
