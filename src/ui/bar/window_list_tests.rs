//! The window list's layout on every form, aesthetic, density, edge and width:
//! buttons inside their container and the band, never over a fixed module or
//! one another, hit areas disjoint and holding their buttons, the run the same
//! with or without the list (the fixed modules never move for it, Start only
//! giving up its search field), an overflow
//! tile when the run fills, and nothing at all when not even the tile fits.

// -- Crate Imports --
use super::layout::{LayoutModule, lay_out};
use super::layout_tests::{bar_size, every_spec, inside, lay_out_default};
use super::spec::{BarSpec, ModuleKind};
use super::window_list::{FitMode, OVERFLOW_KEY, WindowListInput};
use crate::render::{LogicalRect, LogicalSize};

pub(super) fn lay_out_with_list(
    spec: &BarSpec,
    size: LogicalSize,
    slots: usize,
) -> super::layout::BarLayout {
    let start = [
        LayoutModule {
            kind: ModuleKind::StartButton,
            interactive: true,
        },
        LayoutModule {
            kind: ModuleKind::WindowList,
            interactive: true,
        },
    ];
    let end = [
        LayoutModule {
            kind: ModuleKind::Telemetry,
            interactive: false,
        },
        LayoutModule {
            kind: ModuleKind::Clock,
            interactive: false,
        },
    ];
    let input = WindowListInput {
        keys: (1..=slots as u64).collect(),
        children: Vec::new(),
        mode: Some(FitMode::Adaptive),
        hives: 0,
        dock: Vec::new(),
    };
    lay_out(spec, size, &start, &end, &input)
}

fn overlap(first: LogicalRect, second: LogicalRect) -> bool {
    const TOLERANCE: f32 = 1e-3;
    first.left < second.right - TOLERANCE
        && second.left < first.right - TOLERANCE
        && first.top < second.bottom - TOLERANCE
        && second.top < first.bottom - TOLERANCE
}

#[test]
fn buttons_sit_in_the_band_apart_from_everything_with_disjoint_hits() {
    for spec in every_spec() {
        for (width, height) in [(1920.0, 1080.0), (819.0, 614.0)] {
            let size = bar_size(&spec, width, height);
            for slots in [1, 5, 60] {
                let layout = lay_out_with_list(&spec, size, slots);
                for (index, element) in layout.elements.iter().enumerate() {
                    let container = layout.containers[element.container].bounds;
                    assert!(inside(element.visual, container), "{spec:?} {element:?}");
                    if let Some(hit) = element.hit {
                        assert!(inside(element.visual, hit), "{spec:?} {element:?}");
                    }
                    for other in &layout.elements[index + 1..] {
                        assert!(!overlap(element.visual, other.visual), "{spec:?} {slots}");
                        if let (Some(hit), Some(other_hit)) = (element.hit, other.hit) {
                            assert!(!overlap(hit, other_hit), "{spec:?} {slots}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_fixed_modules_never_move_for_the_list_and_start_only_gives_up_its_field() {
    for spec in every_spec() {
        let size = bar_size(&spec, 1920.0, 1080.0);
        let without = lay_out_default(&spec, size);
        let with = lay_out_with_list(&spec, size, 60);
        // Start keeps where it begins; its field may give way to the windows.
        let fixed = |layout: &super::layout::BarLayout| {
            layout
                .elements
                .iter()
                .filter(|element| element.kind != ModuleKind::WindowList)
                .map(|element| match element.kind {
                    ModuleKind::StartButton => LogicalRect { right: element.visual.left, bottom: element.visual.top, ..element.visual },
                    _ => element.visual,
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(fixed(&without), fixed(&with), "{spec:?}");
        let start = |layout: &super::layout::BarLayout| {
            layout.elements.iter().find(|element| element.kind == ModuleKind::StartButton).map(|element| element.compact)
        };
        assert!(start(&with) >= start(&without), "{spec:?}: the field gives way, never the other way round");
    }
}

#[test]
fn a_full_run_ends_in_an_overflow_tile_holding_the_rest() {
    for spec in every_spec() {
        let size = bar_size(&spec, 1920.0, 1080.0);
        let layout = lay_out_with_list(&spec, size, 200);
        let buttons: Vec<u64> = layout
            .elements
            .iter()
            .filter(|element| element.kind == ModuleKind::WindowList)
            .map(|element| element.path.item)
            .collect();
        assert!(buttons.len() < 200, "{spec:?}");
        assert_eq!(buttons.last(), Some(&OVERFLOW_KEY), "{spec:?}");
    }
}

#[test]
fn a_tiny_run_shows_no_list_rather_than_half_a_tile() {
    for spec in every_spec() {
        let size = bar_size(&spec, 280.0, 120.0);
        let layout = lay_out_with_list(&spec, size, 3);
        let band = LogicalRect {
            left: 0.0,
            top: 0.0,
            right: size.width,
            bottom: size.height,
        };
        for element in &layout.elements {
            assert!(inside(element.visual, band), "{spec:?} {element:?}");
        }
    }
}

#[test]
fn on_islands_the_hives_stand_in_an_island_of_their_own_and_docked_keeps_one_group() {
    use super::layout::ContainerKind;
    for spec in every_spec().into_iter().filter(|spec| !spec.is_wide()) {
        let size = bar_size(&spec, 1920.0, 1080.0);
        let start = [
            LayoutModule {
                kind: ModuleKind::StartButton,
                interactive: true,
            },
            LayoutModule {
                kind: ModuleKind::WindowList,
                interactive: true,
            },
        ];
        let input = WindowListInput {
            keys: vec![1, 2, 3, 4],
            children: Vec::new(),
            mode: Some(FitMode::Icons),
            hives: 2,
            dock: Vec::new(),
        };
        let layout = lay_out(&spec, size, &start, &[], &input);
        let container_of = |key: u64| {
            layout
                .elements
                .iter()
                .find(|element| element.kind == ModuleKind::WindowList && element.path.item == key)
                .map(|element| element.container)
        };
        let (hive, window) = (container_of(1), container_of(3));
        assert_eq!(container_of(2), hive, "{spec:?}");
        if spec.is_islands() {
            assert_ne!(hive, window, "{spec:?}");
            let island = |container: Option<usize>| {
                container.is_some_and(|index| matches!(layout.containers[index].kind, ContainerKind::Island { .. }))
            };
            assert!(island(hive) && island(window), "{spec:?}");
        } else {
            assert_eq!(hive, window, "{spec:?}");
        }
    }
}
