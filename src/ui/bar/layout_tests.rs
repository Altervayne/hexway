//! The bar layout's invariants, checked on every form, aesthetic, density,
//! edge, and width: elements inside their containers, containers inside the
//! band, nothing overlapping, hit areas disjoint and full-thickness with the
//! Start button holding the start corner, the empty middle a miss, top and
//! right the mirrors of bottom and left, and a small screen still fitting.

// -- Crate Imports --
use super::layout::{BarLayout, LayoutModule, lay_out};
use super::spec::{BarSpec, ModuleKind};
use super::window_list::WindowListInput;
use crate::config::{BarForm, BarStyle, BarWidth, Details, DockEdge};
use crate::render::{LogicalPoint, LogicalRect, LogicalSize};

pub(super) const EDGES: [DockEdge; 4] = [
    DockEdge::Bottom,
    DockEdge::Top,
    DockEdge::Left,
    DockEdge::Right,
];
pub(super) const FORMS: [BarForm; 2] = [BarForm::Docked, BarForm::Islands];
pub(super) const STYLES: [BarStyle; 2] = [BarStyle::Premium, BarStyle::Console];
pub(super) const THICKNESSES: [f32; 3] = [48.0, 40.0, 32.0];
pub(super) const WIDTHS: [BarWidth; 2] = [BarWidth::Slim, BarWidth::Wide];
pub(super) const TOLERANCE: f32 = 1e-3;

pub(in crate::ui) fn spec(
    edge: DockEdge,
    form: BarForm,
    aesthetic: BarStyle,
    thickness: f32,
    width: BarWidth,
) -> BarSpec {
    BarSpec {
        part: crate::config::BarPart::Whole,
        edge,
        form,
        aesthetic,
        thickness,
        vertical_width: width,
        details: Details::ALL,
        clock_seconds: false,
        lineup: crate::config::BarLineup::home(crate::config::BarModules::of(&crate::config::BarModule::ALL)),
        media_titles: true,
        status_icons: crate::config::StatusIcons::ALL,
        alignment: crate::config::BarAlignment::Left,
        // The suites here pin the media's place in the middle; the other
        // places have their own.
        media_place: crate::config::MediaPlace::Middle,
        centred_media_place: crate::config::CentredMediaPlace::Left,
        start_search: crate::config::StartButtonSearch::WhenRoom,
        show_desktop: true,
        reserved_middle: false,
        language_pair: false,
    }
}

/// The window of a bar of `spec` on a screen of `screen_width` by
/// `screen_height`.
pub(super) fn bar_size(spec: &BarSpec, screen_width: f32, screen_height: f32) -> LogicalSize {
    let band = super::band_thickness(spec.edge, spec.thickness, spec.vertical_width);
    if spec.edge.is_horizontal() {
        LogicalSize {
            width: screen_width,
            height: band + spec.overhang(),
        }
    } else {
        LogicalSize {
            width: band,
            height: screen_height,
        }
    }
}

pub(super) fn lay_out_default(spec: &BarSpec, size: LogicalSize) -> BarLayout {
    let start = [LayoutModule {
        kind: ModuleKind::StartButton,
        interactive: true,
    }];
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
    lay_out(spec, size, &start, &end, &WindowListInput::default())
}

/// Every spec in the matrix.
pub(super) fn every_spec() -> Vec<BarSpec> {
    let mut specs = Vec::new();
    for edge in EDGES {
        for form in FORMS {
            for style in STYLES {
                for thickness in THICKNESSES {
                    for width in WIDTHS {
                        specs.push(spec(edge, form, style, thickness, width));
                    }
                }
            }
        }
    }
    specs
}

pub(super) fn inside(inner: LogicalRect, outer: LogicalRect) -> bool {
    inner.left >= outer.left - TOLERANCE
        && inner.top >= outer.top - TOLERANCE
        && inner.right <= outer.right + TOLERANCE
        && inner.bottom <= outer.bottom + TOLERANCE
}

fn overlap(first: LogicalRect, second: LogicalRect) -> bool {
    first.left < second.right - TOLERANCE
        && second.left < first.right - TOLERANCE
        && first.top < second.bottom - TOLERANCE
        && second.top < first.bottom - TOLERANCE
}

fn band_rect(size: LogicalSize) -> LogicalRect {
    LogicalRect {
        left: 0.0,
        top: 0.0,
        right: size.width,
        bottom: size.height,
    }
}

#[test]
fn the_clock_shows_seconds_in_console_or_when_asked_to() {
    let with = |aesthetic, seconds| BarSpec { clock_seconds: seconds, ..spec(DockEdge::Bottom, BarForm::Docked, aesthetic, 48.0, BarWidth::Slim) };
    assert!(with(BarStyle::Premium, true).shows_seconds(), "premium with seconds on");
    assert!(!with(BarStyle::Premium, false).shows_seconds(), "premium with seconds off");
    assert!(with(BarStyle::Console, false).shows_seconds(), "console always");
}

#[test]
fn every_element_sits_in_its_container_and_every_container_in_the_band() {
    for spec in every_spec() {
        for (width, height) in [(1920.0, 1080.0), (819.0, 614.0)] {
            let size = bar_size(&spec, width, height);
            let layout = lay_out_default(&spec, size);
            let band = band_rect(size);
            assert!(layout.elements.len() >= 2, "{spec:?}");
            for container in &layout.containers {
                assert!(inside(container.bounds, band), "{spec:?} {container:?}");
            }
            for (index, element) in layout.elements.iter().enumerate() {
                let container = layout.containers[element.container].bounds;
                assert!(inside(element.visual, container), "{spec:?} {element:?}");
                for other in &layout.elements[index + 1..] {
                    assert!(!overlap(element.visual, other.visual), "{spec:?}");
                }
            }
            for separator in &layout.separators {
                let point = separator.center;
                assert!(band.contains(point) || point.x == band.right || point.y == band.bottom);
            }
        }
    }
}

#[test]
fn hit_areas_are_disjoint_full_thickness_and_hold_the_start_corner() {
    for spec in every_spec() {
        let size = bar_size(&spec, 1920.0, 1080.0);
        let layout = lay_out_default(&spec, size);
        let hits: Vec<(ModuleKind, LogicalRect)> = layout
            .elements
            .iter()
            .filter_map(|element| element.hit.map(|hit| (element.kind, hit)))
            .collect();
        assert_eq!(hits.len(), 1, "only the Start button answers: {spec:?}");
        let (kind, hit) = hits[0];
        assert_eq!(kind, ModuleKind::StartButton);
        assert!(inside(hit, band_rect(size)));
        let start_visual = layout.elements[0].visual;
        assert!(inside(start_visual, hit), "{spec:?}");
        if spec.edge.is_horizontal() {
            assert_eq!((hit.left, hit.top, hit.bottom), (0.0, 0.0, size.height));
        } else {
            assert_eq!((hit.top, hit.left, hit.right), (0.0, 0.0, size.width));
        }
        // The screen-edge row and the inner edge both hit the button.
        let corner = LogicalPoint { x: 0.0, y: 0.0 };
        let far_corner = LogicalPoint {
            x: size.width - 0.5,
            y: size.height - 0.5,
        };
        assert!(hit.contains(corner));
        assert!(
            !hit.contains(far_corner),
            "the far corner is a miss: {spec:?}"
        );
        // The middle of the bar is a miss.
        let middle = LogicalPoint {
            x: size.width / 2.0,
            y: size.height / 2.0,
        };
        assert!(!hit.contains(middle), "{spec:?}");
    }
}

/// `rect` flipped across the band's cross axis.
fn mirrored(rect: LogicalRect, size: LogicalSize, horizontal: bool) -> LogicalRect {
    if horizontal {
        LogicalRect {
            top: size.height - rect.bottom,
            bottom: size.height - rect.top,
            ..rect
        }
    } else {
        LogicalRect {
            left: size.width - rect.right,
            right: size.width - rect.left,
            ..rect
        }
    }
}

#[test]
fn top_mirrors_bottom_and_right_mirrors_left() {
    for (near, far) in [
        (DockEdge::Bottom, DockEdge::Top),
        (DockEdge::Left, DockEdge::Right),
    ] {
        for form in FORMS {
            for style in STYLES {
                for thickness in THICKNESSES {
                    for width in WIDTHS {
                        let near_spec = spec(near, form, style, thickness, width);
                        let far_spec = spec(far, form, style, thickness, width);
                        let size = bar_size(&near_spec, 1920.0, 1080.0);
                        let near_layout = lay_out_default(&near_spec, size);
                        let far_layout = lay_out_default(&far_spec, size);
                        let horizontal = near.is_horizontal();
                        for (first, second) in near_layout.elements.iter().zip(&far_layout.elements)
                        {
                            assert_eq!(mirrored(first.visual, size, horizontal), second.visual);
                        }
                        for (first, second) in
                            near_layout.containers.iter().zip(&far_layout.containers)
                        {
                            assert_eq!(mirrored(first.bounds, size, horizontal), second.bounds);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn positions_sit_on_the_two_dip_grid() {
    for spec in every_spec() {
        let layout = lay_out_default(&spec, bar_size(&spec, 1920.0, 1080.0));
        let rects = layout
            .elements
            .iter()
            .map(|element| element.visual)
            .chain(layout.containers.iter().map(|container| container.bounds));
        for rect in rects {
            for value in [rect.left, rect.top, rect.right, rect.bottom] {
                assert!(
                    (value / 2.0 - (value / 2.0).round()).abs() < TOLERANCE,
                    "{spec:?} {rect:?}"
                );
            }
        }
    }
}
