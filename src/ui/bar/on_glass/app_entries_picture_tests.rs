//! The menus of the app in front after its name on a top bar, and what they
//! open, measured on glass and written as pictures, placed as the app places
//! them: every entry, the ones folded under the double arrow before the notch,
//! a menu with its ticks and shortcuts, and a submenu beside it.

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use super::super::app_name_picture_tests::lay_over;
use super::super::top_bar_tests::top_bar as spec_of;
use super::app_entries_words_tests::{ENGLISH, FRENCH, Kind, Words};
use super::dock_reads_tests::{BEHIND, Frame};
use super::on_glass_tests::{bar_on, every_glass, top_bar};
use super::picture_tests::wallpaper;
use crate::app::{cascade_placement, leading_placement};
use crate::config::{BarLineup, BarModule, BarModules, BarStyle, DockEdge};
use crate::locale::Catalog;
use crate::platform::{ComApartment, ImagePixels, ScreenRectangle, encode_image};
use crate::render::theme::{GlassBar, GlassPanel, Palette, contrast_ratio};
use crate::render::{DpiScale, LayerPainter, LogicalPoint, LogicalRect, LogicalSize, RenderDevice};
use crate::ui::bar::pointer::PointerEvent;
use crate::ui::bar::{Bar, BarPainter};
use crate::ui::copy::{Access, MENU_BACK, NOT_ANSWERING, NOTHING_HERE};
use crate::ui::widgets::AppName;
use crate::ui::{APP_NAME_TEXT, AppLine, AppMenuPart, FlyoutKey, FlyoutKind, FlyoutRow, MenuAction, NotchFrame, ShelfNotch, ShelfSummary, WindowFlyout};

const HEIGHT: f32 = 340.0;
const BAND: f32 = 32.0;
/// How far a menu stands off the bar, and a submenu off its menu.
const GAP: f32 = 4.0;

/// What a picture is drawn in: a style and its colours, or a glass.
#[derive(Clone)]
enum Look {
    Opaque(BarStyle, Rc<Palette>),
    Glass(Rc<GlassBar>, Rc<GlassPanel>),
}

/// What is open in a picture.
#[derive(Clone, Copy, PartialEq)]
enum Open {
    Nothing,
    /// The fourth entry's menu, with its submenu.
    Entry,
    /// The double arrow's.
    Rest,
    /// An entry's menu that is empty, and one gone a level into that did not
    /// answer.
    Levels,
}

fn row(action: MenuAction, label: &str, kind: Kind) -> FlyoutRow {
    let note = (kind == Kind::Dimmed).then(String::new);
    let access = label.chars().next().map(|letter| Access { letter, at: Some(0) });
    FlyoutRow::Action { action, label: label.to_owned(), note, separated: kind == Kind::Ruled, confirm: None, access }
}

fn bar_of(device: &RenderDevice, look: &Look, words: &Words, open: Option<AppMenuPart>) -> Bar {
    let mut bar = match look {
        Look::Opaque(style, _) => Bar::new(spec_of(*style, true), Catalog::english()),
        Look::Glass(glass, _) => bar_on(top_bar(), Some(glass)),
    };
    bar.spec.lineup = BarLineup::home(BarModules::of(&[BarModule::Clock]));
    let core = device.text_core();
    let width = |text: &str, style| core.measure_context().measure_text(text, style).width;
    bar.set_app_name(Some(AppName::new(words.app.to_owned(), width(words.app, APP_NAME_TEXT))));
    bar.follow_app_entries(words.entries.map(str::to_owned).to_vec(), width);
    bar.set_app_menu_open(open);
    bar
}

fn menu_of(look: &Look, words: &Words, open: Open, catalog: &'static Catalog, shown: usize) -> WindowFlyout {
    let style = if let Look::Opaque(style, _) = look { *style } else { BarStyle::Premium };
    let new = |rows| WindowFlyout::new(FlyoutKind::AppMenu, rows, style, None, catalog).with_access_cues(true).without_mark();
    let children = || words.submenu.map(|label| row(MenuAction::AppLine(9), label, Kind::Line)).to_vec();
    let mut menu = match open {
        Open::Rest => {
            let folded = words.entries.iter().enumerate().skip(shown);
            new(folded.map(|(place, label)| row(MenuAction::AppSubmenu(20 + place as u16), label, Kind::Opens)).collect())
        }
        Open::Levels => new(vec![FlyoutRow::Note { text: catalog.text(NOTHING_HERE).to_owned() }]),
        _ => {
            let lines = words.menu.iter().enumerate();
            let action = |place: usize, kind| if kind == Kind::Opens { MenuAction::AppSubmenu(place as u16) } else { MenuAction::AppLine(place as u16) };
            new(lines.map(|(place, (label, _, kind))| row(action(place, *kind), label, *kind)).collect())
        }
    };
    let carried = words.menu.map(|(_, shortcut, kind)| AppLine { shortcut: (!shortcut.is_empty()).then(|| shortcut.to_owned()), ticked: kind == Kind::Ticked });
    menu.set_app_lines(&Rc::new(carried.to_vec()));
    match open {
        Open::Entry => menu.open_child(children(), 3, true),
        Open::Rest => menu.open_child(children(), 1, false),
        Open::Levels => {
            menu.open_child(children(), 0, false);
            let child = menu.child_mut().expect("open");
            let mut deeper = children();
            deeper.push(FlyoutRow::Note { text: catalog.text(NOT_ANSWERING).to_owned() });
            let back = catalog.text(MENU_BACK).to_owned();
            deeper.push(FlyoutRow::Action { action: MenuAction::LevelBack, label: back, note: None, separated: true, confirm: None, access: None });
            child.show_level(deeper, true);
            menu.on_key(FlyoutKey::Down);
        }
        Open::Nothing => {}
    }
    menu
}

fn surface(device: &RenderDevice, look: &Look, menu: &mut WindowFlyout, dpi: u32) -> ImagePixels {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let context = device.text_core().measure_context();
    menu.fit_text(&|text, style| context.measure_text(text, style).width);
    let size = menu.size();
    let palette = match look {
        Look::Opaque(_, palette) => palette,
        Look::Glass(_, glass) => {
            menu.set_glass(Some(Rc::clone(glass)));
            &glass.opaque
        }
    };
    let size = (scale.logical_to_physical(size.width) as u32, scale.logical_to_physical(size.height) as u32);
    device.draw_pixels_at(size, dpi, |context| menu.painter(palette).paint_base(context)).expect("a drawn menu")
}

/// The notch at rest in the middle of a bar of `length`, with the bar's ground.
fn with_notch(device: &RenderDevice, look: &Look, bar: &Bar, palette: Palette, (length, dpi): (f32, u32)) -> ImagePixels {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let console = matches!(look, Look::Opaque(BarStyle::Console, _));
    let mut notch = ShelfNotch::new(console, LogicalSize { width: length, height: BAND });
    notch.say(&ShelfSummary { files: 3, latest: "notes.txt".to_owned(), unread: false }, Catalog::english(), &device.text_core().measure_context());
    let glass = if let Look::Glass(glass, _) = look { Some(Rc::clone(glass)) } else { None };
    let tint = glass.as_deref().map(|glass| bar.glass_tint(glass)).unwrap_or_default();
    let frame = NotchFrame { palette: &palette, glass: glass.as_deref(), tint: &tint };
    let size = [length, ShelfNotch::window_height()].map(|length| scale.logical_to_physical(length) as u32);
    device.draw_pixels_at((size[0], size[1]), dpi, |context| notch.draw(context, &frame)).expect("a drawn notch")
}

fn draw(device: &RenderDevice, look: &Look, (words, catalog): (&Words, &'static Catalog), (open, length): (Open, f32), dpi: u32) -> ImagePixels {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let pixels = |length: f32| scale.logical_to_physical(length);
    let part = match open {
        Open::Nothing => None,
        Open::Entry | Open::Levels => Some(AppMenuPart::Entry(3)),
        Open::Rest => Some(AppMenuPart::Rest),
    };
    let mut bar = bar_of(device, look, words, part);
    bar.set_ground_lent(true);
    let palette = match look {
        Look::Opaque(_, palette) => **palette,
        Look::Glass(glass, _) => glass.bar,
    };
    let mut band = || {
        let mut painter = BarPainter { bar: &mut bar, palette: &palette, scale };
        device.draw_pixels_at((pixels(length) as u32, pixels(BAND) as u32), dpi, |context| painter.paint_base(context)).expect("a drawn bar")
    };
    let _ = band();
    let band = band();
    let notch = with_notch(device, look, &bar, palette, (length, dpi));
    let (width, height) = (pixels(length) as usize, pixels(HEIGHT) as usize);
    let ground = |x: usize, y: usize| wallpaper(x as f32 / width as f32, y as f32 / height as f32);
    let mut whole: Vec<u8> = (0..width * height)
        .flat_map(|at| {
            let [red, green, blue] = ground(at % width, at / width);
            [blue as u8, green as u8, red as u8, 255]
        })
        .collect();
    lay_over(&mut whole, width, &notch, (0, 0));
    lay_over(&mut whole, width, &band, (0, 0));
    if let Some(part) = part {
        let shown = bar.app_entries_shown().iter().filter(|part| matches!(part, AppMenuPart::Entry(_))).count();
        let mut menu = menu_of(look, words, open, catalog, shown);
        let drawn = surface(device, look, &mut menu, dpi);
        let cell = bar.app_part_anchor(part).expect("on the bar");
        let margin = pixels(WindowFlyout::shadow_margin());
        let window = |menu: &WindowFlyout| (pixels(menu.size().width), pixels(menu.size().height));
        let (cell_left, cell_right) = (pixels(cell.left), pixels(cell.right));
        // The double arrow's menu ends at its cell.
        let left = if part == AppMenuPart::Rest { cell_right - (window(&menu).0 - 2 * margin) } else { cell_left };
        let work = ScreenRectangle { left: 0, top: pixels(BAND), right: width as i32, bottom: height as i32 };
        let cell = ScreenRectangle { left, top: 0, right: cell_right, bottom: pixels(BAND) };
        let at = leading_placement(DockEdge::Top, cell, work, window(&menu), (margin, pixels(GAP)));
        lay_over(&mut whole, width, &drawn, (at.left, at.top));
        let opener = menu.opener().and_then(|opener| match &menu.rows()[opener] {
            FlyoutRow::Action { action, .. } => menu.row_rect(*action),
            _ => menu.first_row_top().map(|top| LogicalRect { left: 0.0, top, right: 0.0, bottom: top }),
        });
        let notch = bar.notch_span().map(|span| span.map(pixels).into());
        if let (Some(opener), Some(child)) = (opener, menu.child_mut()) {
            let drawn = surface(device, look, child, dpi);
            let panel = ScreenRectangle { left: at.left + margin, top: at.top + margin, right: at.right - margin, bottom: at.bottom - margin };
            let spacing = (margin, pixels(GAP), pixels(child.first_row_top().unwrap_or_default()));
            let beside = cascade_placement((DockEdge::Top, notch), (panel, at.top + pixels(opener.top)), work, window(child), spacing);
            lay_over(&mut whole, width, &drawn, (beside.left, beside.top));
        }
    }
    ImagePixels::new(width as u32, height as u32, whole).expect("a picture")
}

fn looks() -> Vec<(String, Look)> {
    let opaque = [("dark", Palette::CORRIDOR), ("light", Palette::CORRIDOR_LIGHT)].into_iter().flat_map(|(ground, palette)| {
        [("premium", BarStyle::Premium), ("console", BarStyle::Console)].map(|(name, style)| (format!("{name}-{ground}"), Look::Opaque(style, Rc::new(palette))))
    });
    let panels = crate::ui::glass_frame_tests::every_glass();
    let glass = every_glass().into_iter().zip(panels).map(|((name, bar), (_, panel))| (format!("glass-{name}"), Look::Glass(bar, panel)));
    opaque.chain(glass).collect()
}

#[test]
fn an_app_s_entries_read_at_rest_hovered_pressed_and_open_over_anything() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        let look = Look::Glass(Rc::clone(&glass), Rc::clone(&crate::ui::glass_frame_tests::every_glass()[0].1));
        for state in ["at rest", "hovered", "pressed", "open"] {
            let part = AppMenuPart::Entry(3);
            let mut bar = bar_of(&device, &look, &ENGLISH, (state == "open").then_some(part));
            Frame::of(&device, &mut bar, &glass.bar, 144);
            let cell = bar.app_part_anchor(part).expect("on the bar");
            let position = LogicalPoint { x: (cell.left + cell.right) / 2.0, y: 16.0 };
            match state {
                "hovered" => drop(bar.on_mouse(PointerEvent::Moved { position })),
                "pressed" => drop(bar.on_mouse(PointerEvent::Pressed { position })),
                _ => {}
            }
            let frame = Frame::of(&device, &mut bar, &glass.bar, 144);
            for (over, behind) in BEHIND {
                let mut most = 1.0_f32;
                for y in 9..23 {
                    let ground = frame.shown((cell.left + 4.0, y as f32), behind);
                    for x in (cell.left + 8.0) as i32 * 2..(cell.right - 8.0) as i32 * 2 {
                        most = most.max(contrast_ratio(frame.shown((x as f32 / 2.0, y as f32), behind), ground));
                    }
                }
                // Thin strokes fall a little short of their own colour.
                assert!(most >= 4.45, "{name}, {state}, over {over}: {most:.2}");
            }
        }
    }
}

/// Run by hand: `cargo test --lib -- --ignored an_app_s_menus_are_written`.
#[test]
#[ignore = "writes pictures"]
fn an_app_s_menus_are_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let _apartment = ComApartment::enter_single_threaded();
    let device = RenderDevice::new().expect("a render device");
    let scenes = [("closed", Open::Nothing, 1536.0), ("open", Open::Entry, 1536.0), ("folded", Open::Nothing, 1024.0), ("rest", Open::Rest, 1280.0), ("rest-narrow", Open::Rest, 1024.0), ("levels", Open::Levels, 1536.0)];
    for (name, look) in looks() {
        for (language, words) in [("en", &ENGLISH), ("fr", &FRENCH)] {
            let catalog = Catalog::bundled(language).expect("bundled");
            for (scene, open, length) in scenes {
                for dpi in if matches!(look, Look::Opaque(..)) { &[96, 144][..] } else { &[144][..] } {
                    let picture = draw(&device, &look, (words, catalog), (open, length), *dpi);
                    let png = encode_image(&picture).expect("encoded");
                    std::fs::write(folder.join(format!("app-menus-{scene}-{language}-{name}-{}.png", dpi * 100 / 96)), png).expect("written");
                }
            }
        }
    }
}
