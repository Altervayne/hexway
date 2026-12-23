//! The two bars of a screen in dock form, laid out as a screen's only bar is:
//! the dock's row (Start, the hives and the windows, and no other island)
//! stands on the bar's centre, and the top bar holds the rest at its end with
//! nothing at its start.

// -- Crate Imports --
use super::layout::{BarLayout, LayoutModule, TrayFit, lay_out_zones};
use super::layout_centred_tests::{centred_logo, overflows, windows};
use super::layout_tests::{STYLES, bar_size, spec};
use super::spec::ModuleKind;
use super::window_list::{FitMode, WindowListInput};
use crate::config::{BarForm, BarStyle, BarWidth, DockEdge, MediaPlace};
use crate::ui::bar::BarSpec;

const LENGTHS: [f32; 3] = [1366.0, 1920.0, 2560.0];

fn module(kind: ModuleKind) -> LayoutModule {
    LayoutModule { kind, interactive: kind != ModuleKind::Telemetry }
}

fn span(layout: &BarLayout) -> (f32, f32) {
    layout.elements.iter().fold((f32::MAX, f32::MIN), |(left, right), element| {
        let bounds = layout.containers[element.container].bounds;
        (left.min(bounds.left), right.max(bounds.right))
    })
}

#[test]
fn a_dock_s_row_stands_centred_with_no_other_island() {
    for style in STYLES {
        for length in LENGTHS {
            for count in [0, 1, 7, 12] {
                let look = centred_logo(BarForm::Islands, style, 48.0);
                let start = [module(ModuleKind::StartButton), module(ModuleKind::WindowList)];
                let list = windows(count, FitMode::Icons, 0);
                let layout = lay_out_zones(&look, bar_size(&look, length, 1080.0), [&start, &[], &[]], &list, TrayFit::default());
                let label = format!("{style:?} {length} n{count}");
                assert!(!overflows(&layout), "{label}");
                assert!(layout.elements.iter().any(|element| element.kind == ModuleKind::StartButton), "{label}");
                let islands = if count == 0 { 1 } else { 2 };
                assert_eq!(layout.containers.len(), islands, "{label}: Start's and the windows'");
                let (left, right) = span(&layout);
                assert!(((left + right) / 2.0 - length / 2.0).abs() <= 2.0, "{label}: {left} to {right}");
            }
        }
    }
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
    look.media_place = MediaPlace::BarEnd;
    look.show_desktop = false;
    look
}
