//! The media's place and the centred bar's edges: at the bar's end the media
//! pack a group gap before the End zone with the premium hairline between;
//! at the left of a centred bar they start at the bar's margin, their
//! hairline after them and the group clear of them; a centred bar's start
//! corner does nothing while a left-aligned bar's still reaches Start; Start
//! opens centred over a centred bar's logo; and a side bar lays out the same
//! whatever its alignment.

// -- Crate Imports --
use super::Bar;
use super::layout::ContainerKind;
use super::layout_centred_tests::{centred, lay_out_lineup, windows};
use super::layout_tests::{FORMS, STYLES, THICKNESSES, TOLERANCE, bar_size, spec};
use super::spec::{BarSpec, ModuleKind};
use super::window_list::FitMode;
use crate::config::{BarAlignment, BarForm, BarStyle, BarWidth, CentredMediaPlace, DockEdge, MediaPlace};
use crate::render::LogicalRect;
use crate::ui::start::START_SIZE;

fn rect_of(layout: &super::layout::BarLayout, kind: ModuleKind) -> LogicalRect {
    layout.elements.iter().find(|element| element.kind == kind).map(|element| element.visual).expect("the element shows")
}

#[test]
fn at_the_bar_s_end_the_media_pack_before_the_end_zone_with_a_hairline_between() {
    for thickness in THICKNESSES {
        for alignment in [BarAlignment::Left, BarAlignment::Centred] {
            let spec = BarSpec {
                alignment,
                media_place: MediaPlace::BarEnd,
                centred_media_place: CentredMediaPlace::BarEnd,
                ..spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, thickness, BarWidth::Slim)
            };
            let layout = lay_out_lineup(&spec, 1920.0, &windows(5, FitMode::Icons, 0), true);
            let media = rect_of(&layout, ModuleKind::Media);
            let telemetry = rect_of(&layout, ModuleKind::Telemetry);
            assert!((media.right + 16.0 - telemetry.left).abs() < TOLERANCE, "{alignment:?} {thickness}");
            let hairline = layout.separators.iter().any(|separator| (separator.center.x - (telemetry.left - 8.0)).abs() < TOLERANCE);
            assert!(hairline, "{alignment:?} {thickness}: the hairline at the end zone's start less 8");
        }
    }
}

#[test]
fn at_the_left_of_a_centred_bar_the_media_start_at_the_margin_and_the_group_keeps_clear() {
    for form in FORMS {
        for thickness in THICKNESSES {
            let spec = centred(form, BarStyle::Premium, thickness);
            let layout = lay_out_lineup(&spec, 1920.0, &windows(5, FitMode::Icons, 0), true);
            let element = layout.elements.iter().find(|element| element.kind == ModuleKind::Media).expect("media show");
            let (start, end) = match layout.containers[element.container].kind {
                ContainerKind::Island { .. } => {
                    let island = layout.containers[element.container].bounds;
                    (island.left, island.right)
                }
                _ => (element.visual.left, element.visual.right),
            };
            let margin = super::metrics::cross_frame(&spec).end_margin;
            assert_eq!(start, margin, "{form:?} {thickness}");
            if form == BarForm::Docked {
                let hairline = layout.separators.iter().any(|separator| (separator.center.x - (end + 8.0)).abs() < TOLERANCE);
                assert!(hairline, "{thickness}: the hairline 8 after the media");
            }
            let clear = if form == BarForm::Islands { 8.0 } else { 16.0 };
            let group = layout.group.expect("a centred group");
            assert!(group.start >= end + clear - TOLERANCE, "{form:?} {thickness}: {} after {end}", group.start);
        }
    }
}

#[test]
fn a_centred_bar_s_start_corner_does_nothing_and_a_left_aligned_one_s_reaches_start() {
    for form in FORMS {
        for style in STYLES {
            for (media, count) in [(false, 0), (false, 7), (true, 0), (true, 14), (true, 35)] {
                let layout = lay_out_lineup(&centred(form, style, 48.0), 1366.0, &windows(count, FitMode::Icons, 0), media);
                let first = layout.elements.iter().filter_map(|element| element.hit).map(|hit| hit.left).fold(f32::MAX, f32::min);
                assert!(first > 0.0, "{form:?} {style:?} {media} n{count}: the first band starts at {first}");
            }
            let left = BarSpec { alignment: BarAlignment::Left, ..centred(form, style, 48.0) };
            let layout = lay_out_lineup(&left, 1920.0, &windows(5, FitMode::Icons, 0), true);
            let start = layout.elements.iter().find(|element| element.kind == ModuleKind::StartButton).expect("Start");
            assert_eq!(start.hit.map(|hit| hit.left), Some(0.0), "{form:?} {style:?}");
        }
    }
}

#[test]
fn start_opens_centred_over_a_centred_bar_and_keeps_the_logo_inside_its_edge() {
    // Start's own width, and its width on a 150 percent bar while it draws at 125.
    for width in [START_SIZE.width, START_SIZE.width * 120.0 / 144.0] {
        for form in FORMS {
            for length in [1920.0, 1366.0] {
                for count in [0, 9, 20, 40] {
                    let spec = centred(form, BarStyle::Premium, 48.0);
                    let mut bar = Bar::new(spec, crate::locale::Catalog::english());
                    bar.layout = lay_out_lineup(&spec, length, &windows(count, FitMode::Icons, 0), true);
                    bar.bar_size = bar_size(&spec, length, 1080.0);
                    let anchor = bar.start_button_anchor_for(width).expect("an anchor");
                    let logo = rect_of(&bar.layout, ModuleKind::StartButton);
                    let logo = (logo.left + logo.right) / 2.0;
                    let left = anchor.rect.left;
                    let half = width / 2.0;
                    let case = format!("{form:?} {length} n{count} {width}");
                    assert!(logo - left >= 24.0 - TOLERANCE && left + width - logo >= 24.0 - TOLERANCE, "{case}");
                    if logo - 24.0 >= length / 2.0 - half && logo + 24.0 <= length / 2.0 + half {
                        assert!((left - (length / 2.0 - half)).abs() < TOLERANCE, "{case}: centred");
                    }
                }
            }
        }
    }
}

#[test]
fn a_left_aligned_bar_s_media_give_way_before_plus_n_too_and_start_keeps_its_field() {
    use super::layout_centred_tests::overflows;
    use super::media_fit::MediaFit;
    for place in [MediaPlace::BarEnd, MediaPlace::Middle] {
        let spec = BarSpec { media_place: place, ..spec(DockEdge::Bottom, BarForm::Docked, BarStyle::Premium, 48.0, BarWidth::Slim) };
        let (mut full, mut untitled, mut minimal) = (0, 0, 0);
        for count in 1..=40 {
            let layout = lay_out_lineup(&spec, 1920.0, &windows(count, FitMode::Icons, 0), true);
            if overflows(&layout) {
                assert_eq!(layout.media_fit, MediaFit::Minimal, "{place:?} n{count}: +N before the media gave way");
                continue;
            }
            let start = layout.elements.iter().find(|element| element.kind == ModuleKind::StartButton).expect("Start");
            assert!(!start.compact, "{place:?} n{count}: the field stays");
            match layout.media_fit {
                MediaFit::Full => full = count,
                MediaFit::Untitled => untitled = count,
                MediaFit::Minimal => minimal = count,
            }
        }
        assert_eq!((full, untitled, minimal), (18, 22, 23), "{place:?}");
    }
}

#[test]
fn a_side_bar_lays_out_the_same_whatever_its_alignment() {
    for edge in [DockEdge::Left, DockEdge::Right] {
        for width in [BarWidth::Slim, BarWidth::Wide] {
            for form in FORMS {
                for style in STYLES {
                    let left = spec(edge, form, style, 48.0, width);
                    let centred = BarSpec { alignment: BarAlignment::Centred, ..left };
                    assert!(!centred.is_centred());
                    let list = windows(7, FitMode::Icons, 0);
                    let rects = |spec: &BarSpec| {
                        let layout = lay_out_lineup(spec, 1080.0, &list, true);
                        layout.elements.iter().map(|element| element.visual).collect::<Vec<_>>()
                    };
                    assert_eq!(rects(&left), rects(&centred), "{edge:?} {width:?} {form:?} {style:?}");
                }
            }
        }
    }
}

#[test]
fn a_centred_bar_shows_the_logo_alone_and_a_cramped_one_clamps() {
    let docked = lay_out_lineup(&centred(BarForm::Docked, BarStyle::Premium, 48.0), 1920.0, &windows(0, FitMode::Icons, 0), false);
    let start = docked.elements.iter().find(|element| element.kind == ModuleKind::StartButton).expect("Start");
    assert!(start.compact, "the logo alone");
    assert_eq!((start.visual.left, start.visual.right), (940.0, 980.0));
    assert!(!docked.group.expect("a group").clamped);
    let cramped = lay_out_lineup(&centred(BarForm::Islands, BarStyle::Console, 48.0), 1366.0, &windows(0, FitMode::Icons, 0), false);
    assert!(cramped.group.expect("a group").clamped, "the bar's end reaches the middle");
}
