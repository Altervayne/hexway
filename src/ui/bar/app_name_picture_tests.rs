//! Pictures of a top bar's name and its menu under it, for the eye: both
//! themes, both styles, two scales, with Start in the corner and without.
//! Written as PNGs into the folder `HEXWAY_PICTURES` names, by hand.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::Bar;
use super::top_bar_tests::top_bar;
use crate::config::{BarLineup, BarModule, BarModules, BarStyle};
use crate::locale::Catalog;
use crate::platform::{ComApartment, ImagePixels, encode_image};
use crate::render::theme::Palette;
use crate::render::{DpiScale, RenderDevice};
use crate::ui::widgets::AppName;
use crate::ui::{APP_NAME_TEXT, AppMenuFacts, AppMenuPart, FlyoutKey, FlyoutKind, OtherScreen, Side, WindowBar, WindowFlyout, app_menu_rows};

/// The usual bar's length and the picture's height, in DIPs.
const LENGTH: f32 = 1280.0;
const HEIGHT: f32 = 330.0;
const BAND: f32 = 32.0;

/// One picture: its name, the app named, Start in the corner, the bar's
/// length, and the open menu's facts with how many times the down key was
/// pressed.
struct Scene {
    name: &'static str,
    app: Option<&'static str>,
    corner: bool,
    length: f32,
    menu: Option<(AppMenuFacts, usize)>,
}

fn scenes() -> Vec<Scene> {
    let second = OtherScreen { number: 2, toward: Some(Side::Right) };
    let window = AppMenuFacts { maximized: false, can_minimize: true, can_maximize: true, can_size: true, barred: None, others: vec![second] };
    let elevated = AppMenuFacts { barred: Some(WindowBar::Administrator), others: Vec::new(), ..window.clone() };
    let long = Some("Quarterly report for the north region, final draft, reviewed by legal and finance, version 12, with every table");
    let scene = |name, app, corner, menu| Scene { name, app, corner, menu, length: LENGTH };
    vec![
        scene("none", None, false, None),
        scene("closed", Some("Visual Studio Code"), false, None),
        scene("open", Some("Visual Studio Code"), false, Some((window.clone(), 0))),
        scene("corner", Some("Notepad"), true, Some((window, 3))),
        scene("elevated", Some("Registry Editor"), false, Some((elevated, 0))),
        scene("long", long, true, None),
        Scene { length: 300.0, ..scene("chevron", long, false, None) },
    ]
}

/// Lay `over`, premultiplied, on `under` with its corner at `(left, top)`.
pub(super) fn lay_over(under: &mut [u8], width: usize, over: &ImagePixels, (left, top): (i32, i32)) {
    let row = over.width() as usize * 4;
    for (y, line) in over.bytes().chunks(row).enumerate() {
        for (x, pixel) in line.chunks(4).enumerate() {
            let (x, y) = (x as i32 + left, y as i32 + top);
            let at = (y.max(0) as usize * width + x.max(0) as usize) * 4;
            if x < 0 || y < 0 || x as usize >= width || at + 4 > under.len() {
                continue;
            }
            let left_through = 255 - u32::from(pixel[3]);
            for (channel, value) in pixel.iter().enumerate() {
                let kept = u32::from(under[at + channel]) * left_through / 255;
                under[at + channel] = (u32::from(*value) + kept).min(255) as u8;
            }
        }
    }
}

fn draw(device: &RenderDevice, scene: &Scene, (style, palette, dpi): (BarStyle, &Palette, u32)) -> ImagePixels {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let pixels = |length: f32| scale.logical_to_physical(length);
    let measure = device.text_core().measure_context();
    let mut look = top_bar(style, scene.length == LENGTH);
    let shown: &[BarModule] = if scene.corner { &[BarModule::StartButton, BarModule::Clock] } else { &[BarModule::Clock] };
    look.lineup = BarLineup::home(BarModules::of(shown));
    let mut bar = Bar::new(look, Catalog::english());
    bar.set_app_name(scene.app.map(|app| AppName::new(app.to_owned(), measure.measure_text(app, APP_NAME_TEXT).width)));
    bar.set_app_menu_open(scene.menu.is_some().then_some(AppMenuPart::Name));
    let band = device
        .draw_pixels_at((pixels(scene.length) as u32, pixels(BAND) as u32), dpi, |context| bar.draw(context, palette))
        .expect("a drawn bar");
    let (width, height) = (pixels(scene.length) as usize, pixels(HEIGHT) as usize);
    let mut whole: Vec<u8> = [120, 104, 96, 255].repeat(width * height);
    lay_over(&mut whole, width, &band, (0, 0));
    if let Some((facts, downs)) = &scene.menu {
        let rows = app_menu_rows(facts, Catalog::english());
        let mut menu = WindowFlyout::new(FlyoutKind::AppMenu, rows, style, None, Catalog::english()).without_mark();
        for _ in 0..*downs {
            menu.on_key(FlyoutKey::Down);
        }
        menu.fit_text(&|text, style| measure.measure_text(text, style).width);
        let size = menu.size();
        let surface = device
            .draw_pixels_at((pixels(size.width) as u32, pixels(size.height) as u32), dpi, |context| menu.draw(context, palette))
            .expect("a drawn menu");
        let anchor = bar.app_name_anchor().expect("a name");
        let margin = WindowFlyout::shadow_margin();
        lay_over(&mut whole, width, &surface, (pixels(anchor.left - margin), pixels(BAND + 4.0 - margin)));
    }
    ImagePixels::new(width as u32, height as u32, whole).expect("a picture")
}

#[test]
#[ignore = "writes pictures to look at, run by hand"]
fn draw_the_name_and_its_menu() {
    let folder = std::env::var_os("HEXWAY_PICTURES").expect("HEXWAY_PICTURES names a folder");
    let _apartment = ComApartment::enter_single_threaded();
    let device = RenderDevice::new().expect("a render device");
    let looks = [("dark", Palette::CORRIDOR), ("light", Palette::CORRIDOR_LIGHT)];
    for scene in scenes() {
        for (theme, palette) in &looks {
            for (style, style_name) in [(BarStyle::Premium, "premium"), (BarStyle::Console, "console")] {
                for dpi in [96, 144] {
                    let picture = draw(&device, &scene, (style, palette, dpi));
                    let name = format!("{}-{theme}-{style_name}-{dpi}.png", scene.name);
                    let png = encode_image(&picture).expect("encoded");
                    std::fs::write(Path::new(&folder).join(name), png).expect("a written picture");
                }
            }
        }
    }
}
