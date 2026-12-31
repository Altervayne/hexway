//! The language cell on the bars it can stand on, drawn off screen: its width
//! holds whichever keyboard is in use. With `HEXWAY_PICTURES` naming a
//! folder, the cells are written there as PNGs, for the eye.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use crate::config::{BarForm, BarLineup, BarModule, BarModules, BarStyle, BarWidth, DockEdge};
use crate::locale::Catalog;
use crate::platform::{ComApartment, ImagePixels, encode_image};
use crate::render::theme::Palette;
use crate::render::{DpiScale, LogicalRect, RenderDevice};
use crate::ui::bar::app_name_picture_tests::lay_over;
use crate::ui::bar::layout_tests::spec;
use crate::ui::bar::spec::ModuleKind;
use crate::ui::bar::top_bar_tests::top_bar;
use crate::ui::bar::{Bar, BarSpec};
use crate::ui::copy::ShownText;
use crate::ui::{IndicatorKind, IndicatorsShown, LanguageShown};

/// A state of the cell: its letters and the keyboard under them.
const STATES: [(&str, Option<&str>); 4] = [("ENG", Some("FR")), ("ENG", Some("US2")), ("FRA", Some("FR")), ("FRA", None)];
/// The length of a top or bottom bar drawn, and of a side bar.
const LENGTH: f32 = 360.0;
const SIDE_LENGTH: f32 = 260.0;
const MARGIN: f32 = 8.0;

/// The bars pictured, by name, each with how many of the cells are paired.
fn bars(style: BarStyle) -> [(&'static str, BarSpec); 5] {
    let whole = |edge, form, thickness| spec(edge, form, style, thickness, BarWidth::Slim);
    [
        ("normal", whole(DockEdge::Bottom, BarForm::Docked, 48.0)),
        ("thin", whole(DockEdge::Bottom, BarForm::Docked, 32.0)),
        ("thin islands", whole(DockEdge::Bottom, BarForm::Islands, 32.0)),
        ("dock top bar", top_bar(style, false)),
        ("vertical", whole(DockEdge::Left, BarForm::Docked, 48.0)),
    ]
}

/// A drawn bar of `look` showing the state, and where its language cell is.
fn drawn(device: &RenderDevice, mut look: BarSpec, (letters, keyboard): (&str, Option<&str>), dpi: u32, palette: &Palette) -> (ImagePixels, LogicalRect) {
    look.lineup = BarLineup::home(BarModules::of(&[BarModule::QuickSettings, BarModule::Clock]));
    let vertical = !look.edge.is_horizontal();
    let band = super::super::band_thickness(look.edge, look.thickness, look.vertical_width) + look.overhang();
    let (width, height) = if vertical { (band, SIDE_LENGTH) } else { (LENGTH, band) };
    let mut bar = Bar::new(look, Catalog::english());
    let language = LanguageShown {
        letters: ShownText::clean(letters),
        name: ShownText::clean(letters),
        layout: ShownText::default(),
        keyboard: keyboard.map(ShownText::clean),
    };
    bar.set_indicators(IndicatorsShown { in_use: Vec::new(), language: Some(language) });
    let scale = DpiScale::from_dots_per_inch(dpi);
    let pixels = |length: f32| scale.logical_to_physical(length) as u32;
    let picture = device
        .draw_pixels_at((pixels(width), pixels(height)), dpi, |context| bar.draw(context, palette))
        .expect("a drawn bar");
    let kind = ModuleKind::Indicator(IndicatorKind::Language);
    let cell = bar.layout.elements.iter().find(|element| element.kind == kind).expect("laid out").visual;
    (picture, cell)
}

#[test]
fn the_cell_holds_its_place_whichever_keyboard_of_a_pair_is_in_use() {
    let _apartment = ComApartment::enter_single_threaded();
    let device = RenderDevice::new().expect("a render device");
    let folder = std::env::var_os("HEXWAY_PICTURES");
    for (style, style_name) in [(BarStyle::Premium, "premium"), (BarStyle::Console, "console")] {
        for dpi in [96, 144] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let pixels = |length: f32| scale.logical_to_physical(length) as usize;
            // Four states across for each flat bar, then the four side bars in a row.
            let width = pixels(LENGTH + MARGIN) * STATES.len();
            let height = pixels(4.0 * 64.0 + SIDE_LENGTH);
            let mut whole: Vec<u8> = [120, 104, 96, 255].repeat(width * height);
            let mut down = 0.0;
            for (name, look) in bars(style) {
                let mut held = Vec::new();
                for (column, state) in STATES.into_iter().enumerate() {
                    let (picture, cell) = drawn(&device, look, state, dpi, &Palette::CORRIDOR);
                    let step = if name == "vertical" { 80.0 } else { LENGTH + MARGIN };
                    let at = (pixels(column as f32 * step) as i32, pixels(down) as i32);
                    lay_over(&mut whole, width, &picture, at);
                    if state.1.is_some() {
                        held.push(cell);
                    }
                }
                assert!(held.windows(2).all(|pair| pair[0] == pair[1]), "{name} {style_name}: {held:?}");
                if name == "thin islands" {
                    assert_eq!(held[0].width(), 56.0, "one line, room for both");
                }
                down += 64.0;
            }
            if let Some(folder) = &folder {
                let picture = ImagePixels::new(width as u32, height as u32, whole).expect("a picture");
                let png = encode_image(&picture).expect("encoded");
                let file = Path::new(folder).join(format!("{style_name}-{dpi}.png"));
                std::fs::write(file, png).expect("a written picture");
            }
        }
    }
}
