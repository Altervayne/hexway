//! The pictures against what Hexway draws: a dock's own Start and marks, the
//! menus in Start's style, solid glass, the edge the bar stands on, and the
//! line of what stays over a preset.

// -- Crate Imports --
use super::super::SettingsView;
use super::super::content::row_text;
use super::super::model::ScreenLine;
use super::super::pages::Page;
use super::super::rows::{RowId, spec_of};
use super::harness::view;
use super::parts::{Look, Placed, Style};
use super::{Picture, draw_scene};
use crate::config::{BarForm, BarKeys, BarWidth, DockEdge, DockRoom};
use crate::locale::Catalog;
use crate::platform::ImagePixels;
use crate::render::{Color, LogicalRect, RenderDevice, SolidReason};

const SIZE: (u32, u32) = (148, 92);
const DOCK: &str = "[look]\nform = dock\n";

/// What choice `index` of the row `id` shows.
fn picture(view: &SettingsView, id: RowId, index: usize) -> Picture {
    view.picture(id, index).expect("a picture")
}

/// `picture` painted alone.
fn painted(device: &RenderDevice, picture: &Picture) -> ImagePixels {
    let whole = LogicalRect { left: 0.0, top: 0.0, right: SIZE.0 as f32, bottom: SIZE.1 as f32 };
    device.draw_pixels_at(SIZE, 96, |context| picture.paint(context, whole)).expect("drawn")
}

fn look_of(picture: &Picture) -> Look {
    match picture {
        Picture::Corner(look) | Picture::Desk { look, .. } | Picture::Grouping { look, .. } | Picture::Hidden { look, .. } => *look,
        other => panic!("{other:?}"),
    }
}

/// How many pixels of the box from `left` and `top` to `right` and `bottom`
/// are `color`.
fn count(pixels: &ImagePixels, (left, top, right, bottom): (usize, usize, usize, usize), color: Color) -> usize {
    let wanted = [color.blue, color.green, color.red].map(|part| (part * 255.0).round() as i32);
    let is = |x: usize, y: usize| {
        let at = (y * SIZE.0 as usize + x) * 4;
        pixels.bytes()[at..at + 3].iter().zip(wanted).all(|(byte, wanted)| (i32::from(*byte) - wanted).abs() < 6)
    };
    (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))).filter(|(x, y)| is(*x, *y)).count()
}

/// Whether two pictures are the same in the box.
fn same_in(one: &ImagePixels, other: &ImagePixels, (left, top, right, bottom): (usize, usize, usize, usize)) -> bool {
    let row = |pixels: &ImagePixels, y: usize| {
        let from = y * SIZE.0 as usize * 4;
        pixels.bytes()[from + left * 4..from + right * 4].to_vec()
    };
    (top..bottom).all(|y| row(one, y) == row(other, y))
}

#[test]
fn a_dock_has_start_on_a_tile_and_marks_of_its_own_and_no_thickness_reaches_it() {
    let device = RenderDevice::new().expect("a render device");
    let window = |more: &str| view(&format!("{DOCK}{more}"), "");
    let (plain, thick) = (window("details = none\nthickness = 32\n"), window("details = all\nthickness = 64\n"));
    for (id, index) in [(RowId::Form, 2), (RowId::DockStart, 0), (RowId::DockStart, 1), (RowId::Preset, 0), (RowId::Grouping, 0)] {
        let drawn = |window: &SettingsView| painted(&device, &picture(window, id, index)).bytes().to_vec();
        assert!(drawn(&plain) == drawn(&thick), "{id:?} {index}");
    }
    let docked = |window: &SettingsView| painted(&device, &picture(window, RowId::Form, 0)).bytes().to_vec();
    assert!(docked(&plain) != docked(&thick), "a bar has both");

    let form = picture(&plain, RowId::Form, 2);
    let (pixels, palette) = (painted(&device, &form), look_of(&form).palette);
    // Five squares of 16 from 24: Start's tile first, then the app in front.
    let (tile, app) = ((24, 66, 40, 82), (44, 82, 60, 87));
    assert!(count(&pixels, tile, palette.surface_control) > 60, "a tile");
    assert!((20..90).contains(&count(&pixels, tile, palette.accent)), "the logo on it");
    assert!((8..24).contains(&count(&pixels, app, palette.active_line)), "a line, shorter than its app");
    assert_eq!(count(&pixels, (64, 82, 80, 87), palette.active_line), 0);
    let marked = |left: usize| 80 - count(&pixels, (left, 82, left + 16, 87), palette.surface_raised);
    assert!((6..12).contains(&marked(64)), "two dots for two windows");
    assert_eq!((marked(84), marked(104) * 2), (0, marked(64)), "none without a window, one for one");
}

#[test]
fn a_console_bar_has_the_hexagon_and_the_angled_marks_whatever_the_details_say() {
    for preset in ["dock", "mono"] {
        let window = |style: &str| look_of(&picture(&view(&format!("[look]\npreset = {preset}\nform = islands\n{style}"), ""), RowId::Form, 1));
        let (own, console) = (window(""), window("bar_style = console\n"));
        assert_eq!((own.hexagon, own.angled), (false, false), "{preset}");
        assert_eq!((console.hexagon, console.angled), (true, true), "{preset}");
        assert_eq!(console.style, Style::Console);
    }
}

#[test]
fn the_menus_are_drawn_in_start_s_style_and_not_the_bar_s() {
    let device = RenderDevice::new().expect("a render device");
    let window = |more: &str| view(&format!("{DOCK}{more}"), "");
    for (settings, bar, menu) in [
        ("bar_style = console\n", Style::Console, Style::Premium),
        ("start_style = console\n", Style::Premium, Style::Console),
        ("style = glass\nstart_style = console\n", Style::Glass, Style::Glass),
    ] {
        for id in [RowId::Preset, RowId::DockStart] {
            let look = look_of(&picture(&window(settings), id, 0));
            assert_eq!((look.style, look.menu), (bar, menu), "{settings} {id:?}");
        }
    }
    // Start's style alone changes the menu and nothing below it.
    for id in [RowId::Preset, RowId::DockStart] {
        let drawn = |more: &str| painted(&device, &picture(&window(more), id, 0));
        let (premium, console) = (drawn(""), drawn("start_style = console\n"));
        assert!(!same_in(&premium, &console, (0, 0, 148, 55)), "{id:?}");
        assert!(same_in(&premium, &console, (0, 59, 148, 92)), "{id:?}");
    }
}

#[test]
fn glass_that_shows_solid_is_drawn_solid_wherever_it_is_the_style_in_use() {
    let mut window = view("[look]\nstyle = glass\nform = dock\nbar_style = console\n", "");
    let styles = |window: &SettingsView| {
        let looks = [(RowId::Preset, 3), (RowId::Form, 1), (RowId::DockStart, 1), (RowId::Grouping, 0)];
        looks.map(|(id, index)| look_of(&picture(window, id, index))).map(|look| (look.style, look.menu))
    };
    assert_eq!(styles(&window), [(Style::Glass, Style::Glass); 4]);
    let key = |window: &SettingsView| match picture(window, RowId::BarStyle, 2) {
        Picture::Piece(_, style, _) => style,
        other => panic!("{other:?}"),
    };
    assert_eq!(key(&window), Style::Glass);
    for reason in [SolidReason::ContrastTheme, SolidReason::EnergySaver] {
        window.model.glass_solid = Some(reason);
        assert_eq!(styles(&window), [(Style::Premium, Style::Premium); 4], "{reason:?}");
        assert_eq!(key(&window), Style::Premium);
    }
}

#[test]
fn a_dock_and_a_slim_bar_down_a_side_group_icons_alone_and_a_wide_one_has_the_names() {
    let labelled = |form: BarForm, edge: DockEdge, width: BarWidth, buttons: &str| {
        let mut window = view(&format!("[window_list]\nbuttons = {buttons}\n"), "");
        window.model.settings.look.form = form;
        (window.model.screens[0].bar.edge, window.model.screens[0].bar.width) = (edge, width);
        match picture(&window, RowId::Grouping, 0) {
            Picture::Grouping { labelled, .. } => labelled,
            other => panic!("{other:?}"),
        }
    };
    let (slim, wide) = (BarWidth::Slim, BarWidth::Wide);
    assert!(labelled(BarForm::Docked, DockEdge::Bottom, slim, "labels"));
    assert!(!labelled(BarForm::Docked, DockEdge::Top, wide, "icons"));
    assert!(!labelled(BarForm::Dock, DockEdge::Bottom, wide, "labels"));
    assert!(!labelled(BarForm::Islands, DockEdge::Left, slim, "labels"));
    assert!(labelled(BarForm::Docked, DockEdge::Right, wide, "icons"));
}

#[test]
fn a_bar_stands_on_the_edge_it_has_and_a_dock_on_the_bottom_one() {
    let device = RenderDevice::new().expect("a render device");
    let mut window = view("", "");
    let base = window.model.colours.dark.surface_base;
    // The box each edge's bar covers at least, short of its inner line.
    let edges = [(DockEdge::Bottom, (0, 76, 148, 92)), (DockEdge::Top, (0, 0, 148, 16)), (DockEdge::Left, (0, 0, 18, 92)), (DockEdge::Right, (130, 0, 148, 92))];
    for (edge, _) in edges {
        window.model.screens[0].bar.edge = edge;
        for id in [RowId::Form, RowId::Preset, RowId::Alignment] {
            let pixels = painted(&device, &picture(&window, id, 0));
            let on = |(left, top, right, bottom): (usize, usize, usize, usize)| {
                count(&pixels, (left, top, right, bottom), base) * 10 > (right - left) * (bottom - top) * 4
            };
            let expected = if id == RowId::Alignment && !edge.is_horizontal() { DockEdge::Bottom } else { edge };
            let found: Vec<DockEdge> = edges.into_iter().filter(|(_, area)| on(*area)).map(|(edge, _)| edge).collect();
            assert_eq!(found, [expected], "{edge:?} {id:?}");
        }
        assert_eq!(look_of(&picture(&window, RowId::Form, 2)).edge(), DockEdge::Bottom, "a dock");
        let hidden = painted(&device, &picture(&window, RowId::HiddenLook, 0));
        let accent = window.model.colours.dark.accent;
        let line = match edge {
            DockEdge::Bottom => (0, 89, 40, 92),
            DockEdge::Top => (0, 0, 40, 3),
            DockEdge::Left => (0, 0, 3, 40),
            DockEdge::Right => (145, 0, 148, 40),
        };
        assert!(count(&hidden, line, accent) >= 40, "{edge:?}: the line's mark where Start is");
    }
}

#[test]
fn making_room_stands_on_the_scene_in_the_look_in_use() {
    let device = RenderDevice::new().expect("a render device");
    let look = look_of(&picture(&view(DOCK, ""), RowId::Form, 2));
    let whole = LogicalRect { left: 0.0, top: 0.0, right: SIZE.0 as f32, bottom: SIZE.1 as f32 };
    let scene = device.draw_pixels_at(SIZE, 96, |context| draw_scene(context, whole)).expect("drawn");
    let room = |look: Look, way, played| painted(&device, &Picture::Room { look, way, played });
    assert!(same_in(&scene, &room(look, DockRoom::AlwaysHides, 1.0), (0, 14, 148, 90)), "nothing but the scene, its bar and the line");
    assert!(same_in(&scene, &room(look, DockRoom::Stays, 1.0), (0, 68, 30, 92)), "beside a dock that stays");
    assert!(same_in(&scene, &room(look, DockRoom::SpreadsOut, 0.0), (0, 14, 30, 92)), "round the window that has not grown");
    let start = (38, 68, 52, 90);
    let accent = |look: Look| count(&room(look, DockRoom::Stays, 1.0), start, look.palette.accent);
    let cornered = Look { placed: Placed { cornered: true, ..look.placed }, ..look };
    assert!(accent(look) > 6 && accent(cornered) == 0, "Start on the dock, or not");
    let glass = Look { style: Style::Glass, ..look };
    assert!(!same_in(&room(look, DockRoom::Stays, 1.0), &room(glass, DockRoom::Stays, 1.0), (38, 68, 110, 88)));
}

#[test]
fn glass_shows_its_own_surfaces_under_every_preset_solid_or_not() {
    let mut window = view("[look]\npreset = bridge\nstyle = glass\n", "");
    let glass = window.model.colours.glass.expect("glass");
    let (bar, panel, bridge) = (glass.bars[0], glass.grounds[0], window.model.colours.dark);
    assert!(bar != bridge && panel != bridge);
    for solid in [None, Some(SolidReason::EnergySaver)] {
        window.model.glass_solid = solid;
        for preset in 0..6 {
            let look = look_of(&picture(&window, RowId::Preset, preset));
            assert_eq!((look.palette.surface_raised, look.panel.surface_raised), (bar.surface_raised, panel.surface_raised), "{preset}");
        }
        for (id, index) in [(RowId::Form, 0), (RowId::DockStart, 0), (RowId::Grouping, 0)] {
            let look = look_of(&picture(&window, id, index));
            assert_eq!((look.palette, look.panel), (bar, panel), "{id:?}");
        }
        let Picture::Mode { dark, light, .. } = picture(&window, RowId::Mode, 0) else { panic!("the mode") };
        assert_eq!((dark.palette, light.palette), (glass.bars[0], glass.bars[1]));
        let key = |id, index| match picture(&window, id, index) {
            Picture::Piece(palette, ..) => palette,
            other => panic!("{other:?}"),
        };
        assert_eq!([key(RowId::BarStyle, 2), key(RowId::StartStyle, 2)], [bar, panel]);
        assert_eq!(key(RowId::BarStyle, 0), bridge, "another style has the look's own colours");
    }
}

#[test]
fn a_bar_marks_the_app_in_front_in_the_line_s_colour_and_the_others_in_quieter_ink() {
    let device = RenderDevice::new().expect("a render device");
    let window = view("", "");
    // Bars alone, short of Start and its logo.
    let inks = |picture: &Picture, area| {
        let (pixels, palette) = (painted(&device, picture), look_of(picture).palette);
        [palette.active_line, palette.text_tertiary, palette.accent].map(|ink| count(&pixels, area, ink))
    };
    let [front, others, accent] = inks(&picture(&window, RowId::Preset, 0), (34, 70, 100, 92));
    assert!(front >= 20 && others >= 6 && accent == 0, "a corner: {front} {others} {accent}");
    let [front, _, accent] = inks(&picture(&window, RowId::Form, 0), (24, 70, 100, 92));
    assert!(front >= 10 && accent == 0, "a desk: {front} {accent}");
    for per_app in [0, 1] {
        let [front, others, accent] = inks(&picture(&window, RowId::Grouping, per_app), (28, 74, 100, 92));
        assert!(front >= 8 && others >= 4 && accent == 0, "grouping {per_app}: {front} {others} {accent}");
    }
}

#[test]
fn a_form_a_screen_keeps_of_its_own_is_among_what_stays() {
    let line = |settings: &str, screens: usize| {
        let mut window = view(settings, "");
        let own = window.model.screens[0].clone();
        let written = BarKeys { form: Some(BarForm::Islands), ..BarKeys::default() };
        window.model.screens = (1..=screens).map(|number| ScreenLine { number, written: written.clone(), ..own.clone() }).collect();
        row_text(&window.model, spec_of(RowId::Preset).expect("a row"), None, (false, Page::Appearance, 0), Catalog::english()).help
    };
    assert_eq!(line("", 1), "Your own choices stay: Form on Display 1.");
    assert_eq!(line("[colors]\naccent = ion\n", 2), "Your own choices stay: Accent, Form on Display 1, Display 2.");
}
