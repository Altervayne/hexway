//! The words of the glass rows: search finds them, none is cut in any
//! language, and the page as pictures.

// -- Crate Imports --
use super::copy;
use super::geometry::{Regions, SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE};
use super::glass_harness::{LENS, chosen_view, drawn, view};
use super::rows::RowId;
use super::target::Target;
use crate::locale::{Catalog, offered_languages};
use crate::platform::{ComApartment, encode_image};
use crate::render::theme::{Ground, Palette};
use crate::render::{LogicalRect, RenderDevice, SolidReason, TextStyle};

/// Words a person looks for glass by, each with a row it must find.
#[test]
fn search_finds_glass_by_the_words_people_use_for_it() {
    let words = [
        ("glass", "en", RowId::BarStyle),
        ("transparency", "en", RowId::BarStyle),
        ("glass", "en", RowId::Material),
        ("translucent", "en", RowId::Material),
        ("frosted", "en", RowId::Material),
        ("lens", "en", LENS),
        ("tint", "en", LENS),
        ("verre", "fr", RowId::StartStyle),
        ("transparence", "fr", RowId::Material),
        ("givre", "fr", RowId::Material),
        ("lentille", "fr", LENS),
        ("teinte", "fr", LENS),
    ];
    for (typed, tag, row) in words {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let found = super::search::search_rows(typed, catalog);
        assert!(found.iter().any(|hit| hit.spec.id == row), "{tag} {typed:?} misses {row:?}");
    }
}

#[test]
fn no_word_of_the_glass_rows_is_cut_at_any_width_in_any_language() {
    let device = RenderDevice::new().expect("a render device");
    let measure = device.text_core().measure_context();
    let width = |text: &str, style: TextStyle| measure.measure_text(text, style).width;
    // A row's room: its column inside the card, short of its reset button.
    let room = |size| Regions::of(size).column_width - 2.0 * 16.0 - 32.0;
    for language in offered_languages() {
        let catalog = Catalog::bundled(language).expect("bundled");
        for ground in [Ground::Dark, Ground::Light] {
            for room in room(SETTINGS_MINIMUM_SIZE) as u32..=680 {
                let cells = super::colours::material_cells(ground, room as f32, &width, catalog);
                assert_eq!(cells.columns, 3, "{language:?} {room}");
                let names = copy::MATERIAL_CHOICES.map(|name| width(catalog.text(name), TextStyle::Body));
                let lines = cells.words.iter().flatten().map(|line| width(line, TextStyle::Caption));
                for drawn in names.into_iter().chain(lines) {
                    assert!(drawn <= cells.cell_width, "{language:?} {room}: {drawn} in {}", cells.cell_width);
                }
            }
        }
        // Atop the card, why glass is solid stays on one line inside it.
        let atop = Regions::of(SETTINGS_MINIMUM_SIZE).column_width - 2.0 * 16.0 - 20.0;
        for (key, line) in catalog.every_text() {
            if key.starts_with("settings.reason.solid_") {
                let wide = width(&line, TextStyle::Caption);
                assert!(wide <= atop, "{language:?} {key}: {wide} in {atop}");
            }
        }
        // The two style rows keep their three names whole beside their help.
        let mut view = view("[look]\nstyle = glass\n");
        view.set_catalog(catalog);
        for size in [SETTINGS_MINIMUM_SIZE, SETTINGS_SIZE] {
            view.pending_row = Some(RowId::BarStyle);
            drawn(&device, &mut view, (size, 100), &Palette::CORRIDOR);
            for (index, name) in copy::STYLE_CHOICES.iter().enumerate() {
                let cell: LogicalRect = view.hits.iter().find(|(_, hit)| *hit == Target::Segment(RowId::BarStyle, index)).expect("a segment").0;
                assert!(width(catalog.text(*name), TextStyle::Body) <= cell.width(), "{language:?} {}", catalog.text(*name));
            }
        }
    }
}

/// Writes the page in English and French, on both grounds, at the two widths
/// and scales: the styles, the card over each material, a lens drawn moved,
/// and the card while glass cannot show, into the folder `HEXWAY_PICTURES`
/// names.
/// Run by hand: `cargo test --lib -- --ignored glass_in_settings_is_written`.
#[test]
#[ignore = "writes pictures"]
fn glass_in_settings_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let _apartment = ComApartment::enter_single_threaded();
    let device = RenderDevice::new().expect("a render device");
    let glass = "[look]\nstyle = glass\n";
    let shots: [(&str, String, RowId, Option<SolidReason>); 6] = [
        ("styles-off", "[look]\nstart_style = console\n".to_owned(), RowId::BarStyle, None),
        ("styles", glass.to_owned(), RowId::BarStyle, None),
        ("smoked", glass.to_owned(), RowId::Material, None),
        ("lens", format!("{glass}material = lens\n"), RowId::Material, None),
        ("lens-moved", format!("{glass}material = lens\nlens_colour = #7C7F86\n"), LENS, None),
        ("solid", format!("{glass}material = frosted\n"), RowId::Material, Some(SolidReason::TransparencyOff)),
    ];
    for name in ["en", "fr"] {
        for (ground, theme) in [(Ground::Dark, "dark"), (Ground::Light, "light")] {
            for (shot, look, row, solid) in &shots {
                for (size, at) in [(SETTINGS_SIZE, ""), (SETTINGS_MINIMUM_SIZE, "-least")] {
                    for percent in [100, 150] {
                        let mut view = chosen_view(look, ground);
                        view.set_catalog(Catalog::bundled(name).expect("bundled"));
                        let solid_palette = if ground == Ground::Dark { Palette::CORRIDOR } else { Palette::CORRIDOR_LIGHT };
                        let palette = view.model.colours.glass.map_or(solid_palette, |glass| glass.grounds[usize::from(ground == Ground::Light)]);
                        view.model.glass_solid = *solid;
                        view.set_style(view.model.settings.look.start_style);
                        view.pending_row = Some(*row);
                        let image = drawn(&device, &mut view, (size, percent), &palette);
                        let png = encode_image(&image).expect("encoded");
                        std::fs::write(folder.join(format!("{shot}-{name}-{theme}{at}-{percent}.png")), png).expect("written");
                    }
                }
            }
        }
    }
}
