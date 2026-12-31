//! Every built-in action's name in both languages, on both shapes, at the
//! sizes the ring and the settings card draw: broken only at a space or after
//! a hyphen, and whole but for the names pinned below.

// -- Crate Imports --
use super::draw_tests::{face, stage};
use super::layout::content;
use super::signposts::ring_form;
use crate::render::{RenderDevice, SizedText, TextStyle};
use crate::ring::{Layout, Shape};

/// The live ring's three sizes, and the card's ring at its least width.
const SIZES: [f32; 4] = [0.82, 0.85, 1.0, 1.2];

/// Each name under `[builtin]` in a catalogue's source.
fn built_in_names(source: &str) -> Vec<&str> {
    let lines = source.lines().skip_while(|line| *line != "[builtin]").skip(1);
    let section = lines.take_while(|line| !line.starts_with('['));
    section.filter_map(|line| line.split_once(" = ").map(|(_, name)| name)).collect()
}

#[test]
fn every_built_in_name_is_whole_and_broken_only_between_words() {
    let device = RenderDevice::new().expect("a render device");
    let measurer = device.text_core().measure_context();
    let sources = [include_str!("../../../locales/en.txt"), include_str!("../../../locales/fr.txt")];
    let mut cut = Vec::new();
    for names in sources.map(built_in_names) {
        assert!(names.len() > 20);
        for name in names {
            let item = face(name, None);
            let faces: Vec<_> = (0..8).map(|_| Some(item.clone())).collect();
            let form = ring_form(Shape::Signposts, &faces, &[]);
            let layouts = [
                (TextStyle::Caption, Layout::comb(8, 0.0)),
                (TextStyle::PlateName, form.layout(None, 8, 0.0)),
                (TextStyle::PlateName, form.narrowed().layout(None, 8, 0.0)),
            ];
            for (style, layout) in &layouts {
                let measure = |text: &str| measurer.measure_text(text, *style).width;
                for size in SIZES {
                    for cell in &layout.cells {
                        let boxes = content(&measure, &item, &stage(640.0, 400.0, size), cell);
                        let mut rest = name;
                        for (place, (line, bounds)) in boxes.names.iter().enumerate() {
                            let full = if *style == TextStyle::Caption { 12.0 } else { 13.0 };
                            let sized = SizedText { text: line, size: boxes.name_size, semibold: false, wrap: None };
                            let wide = if boxes.name_size < full { measurer.sized_extent(sized).width } else { measure(line) };
                            let spaced = rest.starts_with(' ');
                            rest = rest.trim_start().strip_prefix(line.as_str()).expect("a piece of the name");
                            let before = &name[..name.len() - rest.len() - line.len()];
                            let between = place == 0 || spaced || before.ends_with(' ') || before.ends_with('-');
                            if !between || wide > bounds.width() + 0.5 {
                                cut.push(format!("{name}: {line} at {size} {style:?} {}", boxes.name_size));
                            }
                        }
                    }
                }
            }
        }
    }
    cut.sort();
    cut.dedup();
    // One word no size still read holds in the smallest boxes: it is cut at its
    // own size, never broken inside.
    let known = [
        "T\u{e9}l\u{e9}chargements: T\u{e9}l\u{e9}chargements at 0.82 Caption 12",
        "T\u{e9}l\u{e9}chargements: T\u{e9}l\u{e9}chargements at 0.82 PlateName 13",
        "T\u{e9}l\u{e9}chargements: T\u{e9}l\u{e9}chargements at 0.85 Caption 12",
        "T\u{e9}l\u{e9}chargements: T\u{e9}l\u{e9}chargements at 0.85 PlateName 13",
    ];
    assert_eq!(cut, known);
}
