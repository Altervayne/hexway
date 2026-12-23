//! The top bar of a screen in dock form, laid out as a screen's only bar is: it
//! holds everything the dock does not at its end, with nothing at its start.

// -- Crate Imports --
use super::layout::{LayoutModule, TrayFit, lay_out_zones};
use super::layout_tests::{STYLES, bar_size, spec};
use super::spec::ModuleKind;
use super::window_list::WindowListInput;
use crate::config::{BarForm, BarPart, BarStyle, BarWidth, DockEdge, MediaPlace};
use crate::ui::bar::BarSpec;

const LENGTHS: [f32; 3] = [1366.0, 1920.0, 2560.0];

fn module(kind: ModuleKind) -> LayoutModule {
    LayoutModule { kind, interactive: kind != ModuleKind::Telemetry }
}

#[test]
fn a_top_bar_holds_everything_else_toward_its_end() {
    let end = [
        ModuleKind::Telemetry,
        ModuleKind::TrayChevron,
        ModuleKind::TrayIcon(0),
        ModuleKind::QuickSettings,
        ModuleKind::Clock,
        ModuleKind::History,
        ModuleKind::Bell,
    ];
    for style in STYLES {
        for length in LENGTHS {
            let look = top_bar(style);
            let modules = end.map(module);
            let zones: [&[LayoutModule]; 3] = [&[], &[module(ModuleKind::Media)], &modules];
            let tray = TrayFit { icons: 1, hidden: true };
            let layout = lay_out_zones(&look, bar_size(&look, length, 1080.0), zones, &WindowListInput::default(), tray);
            for kind in end.into_iter().chain([ModuleKind::Media]) {
                let element = layout.elements.iter().find(|element| element.kind == kind);
                let element = element.unwrap_or_else(|| panic!("{style:?} {length}: {kind:?} is left out"));
                assert!(element.visual.left > length / 2.0 - 200.0, "{style:?} {length}: {kind:?}");
                assert!(element.visual.right <= length && element.visual.bottom <= 32.0, "{style:?} {length}: {kind:?}");
            }
        }
    }
}

fn top_bar(style: BarStyle) -> BarSpec {
    let mut look = spec(DockEdge::Top, BarForm::Docked, style, 32.0, BarWidth::Slim);
    look.part = BarPart::TopBar;
    look.media_place = MediaPlace::BarEnd;
    look.show_desktop = false;
    look
}
