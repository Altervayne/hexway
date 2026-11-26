//! The Hexway mark that came before the logo, a hexagon outline with a line
//! through it, stays gone: no source file names its drawing code or holds its
//! points, and no translation names it. Hexway's own places draw the logo:
//! drawn on a device, its own window's slot and the Get started page show
//! only the logo's two colours, in no ink and on no plate.
//! This file holds the names and points it looks for, so the scan leaves it
//! out.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::logo::draw_listed_glyph;
use super::logo_fill_tests::only_the_two_oranges;
use super::own_logo::draw_own_logo;
use crate::line_cap::rust_files_under;
use crate::render::theme::Palette;
use crate::render::{Color, GlyphFinish, LogicalRect, RenderDevice};
use crate::ui::Page;

/// This file's own name.
const THIS_FILE: &str = "retired_mark_tests.rs";

/// The names the mark's drawing code went by, each found as a whole name.
const RETIRED_NAMES: [&str; 12] = [
    "draw_mark_carrying",
    "MarkLook",
    "MarkState",
    "mark_hexagon",
    "mark_width",
    "draw_own_mark",
    "glyph_settings::HEXWAY",
    "MARK_WIDTH",
    "MARK_HEIGHT",
    "draw_mark",
    "HEXAGON_INSET",
    "line_pieces",
];

/// The mark's points, written without spaces: the glyph's hexagon and its
/// line, and the drawn mark's hexagon inside its box.
const RETIRED_POINTS: [&str; 3] = [
    "Move(2.5,10.0),Line(6.0,4.0),Line(14.0,4.0),Line(17.5,10.0),Line(14.0,16.0),Line(6.0,16.0)",
    "Close,Move(2.5,10.0),Line(17.5,10.0)",
    "HEXAGON_POINT_DEPTH:f32=4.5",
];

/// What the translations called it.
const RETIRED_WORDS: [&str; 3] = ["Hexway mark", "Marque Hexway", "marque Hexway"];

/// Whether `contents` names `name` whole: not as part of a longer name.
fn names_whole(contents: &str, name: &str) -> bool {
    let part_of_name = |character: Option<char>| character.is_some_and(|character| character.is_alphanumeric() || character == '_');
    contents.match_indices(name).any(|(at, _)| {
        !part_of_name(contents[..at].chars().next_back()) && !part_of_name(contents[at + name.len()..].chars().next())
    })
}

/// What of the mark `contents` still holds.
fn traces_in(contents: &str) -> Vec<&'static str> {
    let packed: String = contents.chars().filter(|character| !character.is_whitespace()).collect();
    let names = RETIRED_NAMES.into_iter().filter(|name| names_whole(contents, name));
    let points = RETIRED_POINTS.into_iter().filter(|points| packed.contains(points));
    names.chain(points).collect()
}

/// Every source file but this one, with its path from the crate root.
fn source_files() -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<PathBuf> = Vec::new();
    rust_files_under(&root.join("src"), &mut files);
    files
        .into_iter()
        .filter(|path| path.file_name().is_none_or(|name| name != THIS_FILE))
        .map(|path| {
            let shown = path.strip_prefix(root).unwrap_or(&path).display().to_string().replace('\\', "/");
            (shown, std::fs::read_to_string(&path).expect("source file is readable"))
        })
        .collect()
}

#[test]
fn the_scan_finds_the_mark_s_names_and_points_however_they_are_laid_out() {
    let glyph = "pub const OLD: Glyph = glyph(&[\n    Move(2.5, 10.0),\n    Line(6.0, 4.0),\n    \
                 Line(14.0, 4.0),\n    Line(17.5, 10.0),\n    Line(14.0, 16.0),\n    Line(6.0, 16.0),\n    \
                 Close,\n    Move(2.5, 10.0),\n    Line(17.5, 10.0),\n]);";
    assert_eq!(traces_in(glyph), [RETIRED_POINTS[0], RETIRED_POINTS[1]]);
    assert_eq!(traces_in("const HEXAGON_POINT_DEPTH: f32 = 4.5;"), [RETIRED_POINTS[2]]);
    assert_eq!(traces_in("draw_mark_carrying(context, center, look)"), ["draw_mark_carrying"]);
    assert_eq!(traces_in("fn draw_mark(context: &mut RenderContext<'_>)"), ["draw_mark"]);
    assert_eq!(traces_in("const HEXAGON_INSET: f32 = 2.0;"), ["HEXAGON_INSET"]);
    assert_eq!(traces_in("for piece in line_pieces(bounds) {"), ["line_pieces"]);
    assert!(traces_in("self.draw_marks(context); self.draw_mark_halo(context);").is_empty(), "other names");
    assert!(traces_in("draw_logo(context, bounds)").is_empty());
}

#[test]
fn no_source_file_names_the_mark_s_drawing_or_holds_its_points() {
    let files = source_files();
    assert!(files.iter().any(|(shown, _)| shown == "src/ui/glyphs/logo.rs"), "the walk reached the glyphs");
    assert!(!files.iter().any(|(shown, _)| shown.ends_with(THIS_FILE)), "this file is left out");
    for (shown, contents) in &files {
        assert!(traces_in(contents).is_empty(), "{shown} holds the old mark: {:?}", traces_in(contents));
    }
}

#[test]
fn the_own_window_slot_and_the_get_started_page_draw_only_the_logo() {
    let device = RenderDevice::new().expect("a render device");
    let ink = Color::from_rgb8(0x20, 0xA0, 0xF0);
    let logo = Palette::CORRIDOR.logo;
    for dpi in [96, 120, 144, 168] {
        // A 48 DIP square.
        let square = 48 * dpi / 96;
        // A Small tile's glyph box, the window list's two icon sizes, and a
        // larger box.
        for side in [14.0, 16.0, 24.0, 32.0] {
            let bounds = LogicalRect { left: 8.0, top: 8.0, right: 8.0 + side, bottom: 8.0 + side };
            let slot = device.draw_pixels(square, dpi, |context| draw_own_logo(context, bounds, &logo, 1.0)).expect("drawn");
            let page = device
                .draw_pixels(square, dpi, |context| {
                    draw_listed_glyph(context, Page::GetStarted.glyph(), bounds, ink, &logo, GlyphFinish::Round)
                })
                .expect("drawn");
            for (name, pixels) in [("the own slot", slot), ("the Get started page", page)] {
                let shown = pixels.bytes().chunks(4).filter(|pixel| pixel[3] >= 128).count();
                assert!(shown > 16 * 16 / 8, "{name} draws the logo, {side} DIP at {dpi}");
                assert!(only_the_two_oranges(pixels.bytes()), "{name}: only the logo, {side} DIP at {dpi}");
            }
        }
    }
}

#[test]
fn no_translation_names_the_mark() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
    for language in ["en.txt", "fr.txt"] {
        let text = std::fs::read_to_string(root.join(language)).expect("a translation");
        for words in RETIRED_WORDS {
            assert!(!text.contains(words), "{language} says {words}");
        }
    }
}
