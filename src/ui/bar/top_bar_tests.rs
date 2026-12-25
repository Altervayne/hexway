//! The top bar with everything on it: the reserved middle stays empty at every
//! screen width, things leave in their order, the pointer finds what is drawn,
//! and every other bar is laid out as before.

// -- Crate Imports --
use super::layout::{BarLayout, ContainerKind, LayoutModule, TrayFit, lay_out_zones};
use super::layout_tests::{STYLES, bar_size, spec};
use super::media_fit::MediaFit;
use super::spec::ModuleKind;
use super::window_list::WindowListInput;
use super::{Bar, PointerEvent};
use crate::config::{BarForm, BarPart, BarStyle, BarWidth, DockEdge, MediaPlace};
use crate::locale::Catalog;
use crate::render::LogicalPoint;
use crate::ui::bar::BarSpec;
use crate::ui::hover_card::CardTarget;
use crate::ui::status::IndicatorKind;
use crate::ui::widgets::{BarChip, BarChipKind, BarChips, ChipSize};

pub(super) const ON_BAR: usize = 8;
const RUN: ModuleKind = ModuleKind::Chip(BarChipKind::Run, ChipSize { full: 170, short: 46 });
const WATCH: ModuleKind = ModuleKind::Chip(BarChipKind::Watch, ChipSize { full: 98, short: 0 });

pub(super) fn top_bar(style: BarStyle, reserved: bool) -> BarSpec {
    let mut look = spec(DockEdge::Top, BarForm::Docked, style, 32.0, BarWidth::Slim);
    look.part = BarPart::TopBar;
    look.media_place = MediaPlace::BarEnd;
    look.show_desktop = false;
    look.clock_seconds = true;
    look.reserved_middle = reserved;
    look
}

/// Everything a top bar can hold at once, in the order it draws.
pub(super) fn everything() -> Vec<ModuleKind> {
    let mut kinds = vec![RUN, WATCH, ModuleKind::RecordingDot, ModuleKind::Telemetry, ModuleKind::TrayChevron];
    kinds.extend((0..ON_BAR as u8).map(ModuleKind::TrayIcon));
    kinds.extend(IndicatorKind::ALL.map(ModuleKind::Indicator));
    kinds.extend([
        ModuleKind::QuickSettings,
        ModuleKind::History,
        ModuleKind::Bell,
        ModuleKind::WorldClocks(3),
        ModuleKind::Clock,
    ]);
    kinds
}

pub(super) fn module(kind: ModuleKind) -> LayoutModule {
    LayoutModule { kind, interactive: true }
}

fn lay(look: &BarSpec, length: f32) -> BarLayout {
    let end: Vec<LayoutModule> = everything().into_iter().map(module).collect();
    let media = [module(ModuleKind::Media)];
    let tray = TrayFit { icons: ON_BAR, hidden: true };
    let size = bar_size(look, length, 1080.0);
    lay_out_zones(look, size, [&[], &media, &end], &WindowListInput::default(), tray)
}

fn has(layout: &BarLayout, kind: ModuleKind) -> bool {
    layout.elements.iter().any(|element| element.kind == kind)
}

#[test]
fn nothing_crosses_the_reserved_middle_and_what_always_stays_is_there() {
    for style in STYLES {
        for length in [1280.0, 1366.0, 1920.0, 2560.0] {
            let layout = lay(&top_bar(style, true), length);
            let bound = length / 2.0 + 84.0;
            let said = format!("{style:?} {length}");
            for element in &layout.elements {
                assert!(element.visual.left >= bound, "{said}: {:?}", element.kind);
                assert!(element.visual.right <= length - 12.0, "{said}: {:?}", element.kind);
                assert!(element.hit.is_none_or(|hit| hit.left >= bound), "{said}: {:?}", element.kind);
            }
            for container in layout.containers.iter().filter(|held| held.kind != ContainerKind::Strip) {
                assert!(container.bounds.left >= bound, "{said}");
            }
            for separator in &layout.separators {
                assert!(separator.center.x >= bound, "{said}");
            }
            for kind in [RUN, WATCH, ModuleKind::RecordingDot, ModuleKind::QuickSettings, ModuleKind::Clock, ModuleKind::History, ModuleKind::Bell] {
                assert!(has(&layout, kind), "{said}: {kind:?}");
            }
            let mut visuals: Vec<_> = layout.elements.iter().map(|element| element.visual).collect();
            visuals.sort_by(|first, second| first.left.total_cmp(&second.left));
            assert!(visuals.windows(2).all(|pair| pair[0].right <= pair[1].left + 1e-3), "{said}");
        }
    }
}

fn clock_width(layout: &BarLayout) -> f32 {
    layout.elements.iter().find(|element| element.kind == ModuleKind::Clock).map_or(0.0, |element| element.visual.width())
}

/// How far each thing has given way, later-leaving things last.
fn given_way(layout: &BarLayout) -> [usize; 7] {
    let chip_words = layout.elements.iter().any(|element| element.kind == RUN && element.compact);
    [
        usize::from(!has(layout, ModuleKind::Telemetry)),
        usize::from(!has(layout, ModuleKind::WorldClocks(3))),
        usize::from(chip_words),
        layout.tray_fold,
        usize::from(!has(layout, ModuleKind::Media) || layout.media_fit > MediaFit::Full),
        usize::from(clock_width(layout) <= 80.0),
        usize::from(!has(layout, ModuleKind::Media)),
    ]
}

#[test]
fn telemetry_world_clocks_and_chip_words_leave_before_the_tray_folds_and_the_title_goes() {
    for style in STYLES {
        let mut before = [0; 7];
        for length in (320..=1000).rev().map(|half| half as f32 * 4.0) {
            let now = given_way(&lay(&top_bar(style, true), length));
            assert!(before.iter().zip(now).all(|(old, new)| *old <= new), "{style:?} {length}: {now:?}");
            let [telemetry, world, words, fold, title, date, media] = now;
            assert!(world <= telemetry, "{style:?} {length}: telemetry leaves before the world clocks");
            assert!(words <= world, "{style:?} {length}: the chips' words wait for the world clocks");
            assert!(fold == 0 || words == 1, "{style:?} {length}: the tray waits for the chips' words");
            assert!(title == 0 || fold == ON_BAR, "{style:?} {length}: the title waits for the tray");
            assert!(date == 0 || title == 1, "{style:?} {length}");
            assert!(media == 0 || date == 1, "{style:?} {length}");
            before = now;
        }
        assert_eq!(given_way(&lay(&top_bar(style, true), 4000.0)), [0; 7], "{style:?}: a wide bar gives nothing up");
    }
}

#[test]
fn a_screen_that_is_not_the_main_one_reserves_nothing() {
    let layout = lay(&top_bar(BarStyle::Premium, false), 1920.0);
    assert!(layout.elements.iter().any(|element| element.visual.left < 1920.0 / 2.0 + 84.0));
    assert!(has(&layout, ModuleKind::Telemetry) && has(&layout, ModuleKind::Media));
}

#[test]
fn the_pointer_finds_each_element_where_it_is_drawn_and_nothing_in_the_middle() {
    for style in STYLES {
        for length in [1280.0, 1920.0] {
            let look = top_bar(style, true);
            let mut bar = Bar::new(look, Catalog::english());
            bar.layout = lay(&look, length);
            for element in bar.layout.elements.clone() {
                let centre = LogicalPoint {
                    x: (element.visual.left + element.visual.right) / 2.0,
                    y: (element.visual.top + element.visual.bottom) / 2.0,
                };
                bar.on_mouse(PointerEvent::Moved { position: centre });
                assert_eq!(bar.interaction.hovered, Some(element.path), "{style:?} {length}: {:?}", element.kind);
            }
            for x in [8.0, length / 2.0 - 40.0, length / 2.0, length / 2.0 + 80.0] {
                bar.on_mouse(PointerEvent::Moved { position: LogicalPoint { x, y: 16.0 } });
                assert_eq!(bar.interaction.hovered, None, "{style:?} {length}: {x}");
            }
        }
    }
}

#[test]
fn the_clock_holds_the_corner_with_history_just_before_the_bell() {
    let kinds = |look| {
        let bar = Bar::new(look, Catalog::english());
        bar.modules_for(super::layout::Zone::End).iter().map(|held| held.kind).collect::<Vec<_>>()
    };
    let top = kinds(top_bar(BarStyle::Premium, true));
    assert_eq!(top[top.len() - 3..], [ModuleKind::History, ModuleKind::Bell, ModuleKind::Clock]);
    let docked = kinds(spec(DockEdge::Top, BarForm::Docked, BarStyle::Premium, 32.0, BarWidth::Slim));
    assert_eq!(docked[docked.len() - 3..], [ModuleKind::Clock, ModuleKind::History, ModuleKind::Bell]);
}

#[test]
fn the_chips_stand_before_everything_and_come_and_go_with_what_they_say() {
    let layout = lay(&top_bar(BarStyle::Premium, false), 2560.0);
    let left = |kind| layout.elements.iter().find(|element| element.kind == kind).map(|element| element.visual.left);
    assert!(left(RUN) < left(WATCH) && left(WATCH) < left(ModuleKind::Media));
    assert!(left(ModuleKind::History) < left(ModuleKind::Bell), "History keeps its place before the bell");
    let mut bar = Bar::new(top_bar(BarStyle::Premium, true), Catalog::english());
    let chips = |line: Option<&str>| BarChips {
        run: line.map(|line| BarChip::new(line.to_owned(), Some("1/3".to_owned()), vec![line.to_owned()], |text| text.len() as f32 * 6.0)),
        watch: None,
    };
    let celled = |bar: &Bar| bar.modules_for(super::layout::Zone::End).iter().any(|held| matches!(held.kind, ModuleKind::Chip(..)));
    assert!(bar.set_chips(chips(Some("Morning, 1 of 3"))));
    assert!(celled(&bar));
    assert!(bar.set_chips(chips(Some("Morning, 2 of 3"))), "a new step is drawn");
    assert!(!bar.set_chips(chips(Some("Morning, 2 of 3"))));
    let tip = bar.card_content(CardTarget::BarChip(BarChipKind::Run)).map(|card| card.lines);
    assert_eq!(tip, Some(vec!["Morning, 2 of 3".to_owned()]));
    assert!(bar.set_chips(chips(None)));
    assert!(!celled(&bar));
    assert_eq!(bar.card_content(CardTarget::BarChip(BarChipKind::Run)), None);
}

#[test]
fn every_chip_gives_a_hover_tip_with_its_words_or_without() {
    for length in [1280.0, 2560.0] {
        let look = top_bar(BarStyle::Premium, true);
        let mut bar = Bar::new(look, Catalog::english());
        bar.layout = lay(&look, length);
        for (kind, cell) in [(BarChipKind::Run, RUN), (BarChipKind::Watch, WATCH)] {
            let element = bar.layout.elements.iter().find(|element| element.kind == cell).copied();
            let element = element.unwrap_or_else(|| panic!("{length}: {kind:?} is left out"));
            bar.interaction.hovered = Some(element.path);
            assert_eq!(bar.hovered_card(), Some((CardTarget::BarChip(kind), element.visual)));
        }
    }
}

#[test]
fn at_1920_both_chips_leave_room_for_the_tray_icons_and_the_media_title() {
    for style in STYLES {
        let mut kinds = vec![RUN, WATCH, ModuleKind::RecordingDot, ModuleKind::TrayChevron];
        kinds.extend((0..5).map(ModuleKind::TrayIcon));
        kinds.extend([ModuleKind::Indicator(IndicatorKind::Microphone), ModuleKind::QuickSettings]);
        kinds.extend([ModuleKind::History, ModuleKind::Bell, ModuleKind::Clock]);
        let end: Vec<LayoutModule> = kinds.into_iter().map(module).collect();
        let look = top_bar(style, true);
        let tray = TrayFit { icons: 5, hidden: true };
        let zones: [&[LayoutModule]; 3] = [&[], &[module(ModuleKind::Media)], &end];
        let layout = lay_out_zones(&look, bar_size(&look, 1920.0, 1080.0), zones, &WindowListInput::default(), tray);
        assert_eq!(layout.media_fit, MediaFit::Full, "{style:?}");
        assert!(layout.tray_fold < 5, "{style:?}: every tray icon folded");
    }
}

#[test]
fn start_in_the_corner_takes_the_pointer_and_opens_off_the_band() {
    for (style, reserved) in STYLES.into_iter().flat_map(|style| [(style, true), (style, false)]) {
        for length in [1280.0, 1366.0, 1920.0] {
            let look = top_bar(style, reserved);
            let mut bar = Bar::new(look, Catalog::english());
            let zones = [vec![module(ModuleKind::StartButton)], vec![], vec![module(ModuleKind::Clock)]];
            let size = bar_size(&look, length, 1080.0);
            let tray = TrayFit { icons: 0, hidden: false };
            bar.layout = lay_out_zones(&look, size, zones.each_ref().map(Vec::as_slice), &WindowListInput::default(), tray);
            bar.bar_size = size;
            let start = bar.layout.elements.iter().find(|element| element.kind == ModuleKind::StartButton).expect("Start");
            let (visual, hit) = (start.visual, start.hit.expect("a hit area"));
            let said = format!("{style:?} {reserved} {length}");
            assert!(visual.left < 16.0 && start.compact, "{said}: the logo at the left end");
            assert!(hit.left == 0.0 && hit.right >= visual.right && hit.right < length / 2.0 - 84.0, "{said}: {hit:?}");
            assert!(bar.start_button_at(LogicalPoint { x: 1.0, y: 1.0 }), "{said}: the screen's corner");
            let anchor = bar.start_button_anchor().expect("an anchor");
            assert_eq!((anchor.rect.left, anchor.rect.bottom, anchor.seam_center), (0.0, size.height + 8.0, None), "{said}");
        }
    }
}
