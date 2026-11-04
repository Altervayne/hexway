//! Favourites: the palette records of Hexpick's `settings.ini`, two classes
//! of their own beside Hexway's. `[palette.<id>]` holds a name and an order;
//! `[swatch.<palette>.<id>]` names its palette in its header, as a routine
//! step names its routine, and holds a colour, a name and an order. A colour
//! is `#RRGGBB` only. A record that does not read is kept in the file, not
//! used, and reported; records without an order follow the ordered ones in
//! file order.

// -- Crate Imports --
use crate::config::HexColour;
use crate::config::StoreOperation;
use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
use crate::config::ini::{IniDocument, IniSection};
use crate::config::start::{StartProblem, is_record_id};
use crate::config::values::{non_empty_value, read_value, report_unknown_keys};

const PALETTE_CLASS: &str = "palette";
const SWATCH_CLASS: &str = "swatch";
const KEY_NAME: &str = "name";
const KEY_ORDER: &str = "order";
const KEY_COLOR: &str = "color";

const EXPECTED_COLOUR: &str = "a colour written #RRGGBB";
const EXPECTED_ORDER: &str = "a whole number, 0 or more";

// ###########
// # Records #
// ###########

/// A palette and its swatches, in order. Its name is absent until the
/// person gives one; the interface then shows the catalog's word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    pub id: String,
    pub name: Option<String>,
    pub swatches: Vec<Swatch>,
}

/// One colour of a palette. Its name is absent when the hex is all it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swatch {
    pub id: String,
    pub colour: HexColour,
    pub name: Option<String>,
}

/// A colour as Hexpick stores it: `#` and six hex digits, in either case.
pub fn stored_colour(text: &str) -> Option<HexColour> {
    let text = text.trim();
    if text.starts_with('#') {
        HexColour::parse(text)
    } else {
        None
    }
}

/// Whether a section name is shaped like a palette or a swatch, whatever
/// its id.
pub(super) fn is_favourite_record(name: &str) -> bool {
    name.split_once('.').is_some_and(|(class, _)| {
        class.eq_ignore_ascii_case(PALETTE_CLASS) || class.eq_ignore_ascii_case(SWATCH_CLASS)
    })
}

// ###########
// # Reading #
// ###########

/// Every palette of `document` with its swatches, in order.
pub(super) fn read_palettes(document: &IniDocument, diagnostics: &mut Vec<Diagnostic>) -> Vec<Palette> {
    let mut palettes: Vec<(Option<u32>, Palette)> = Vec::new();
    let mut swatches: Vec<(Option<u32>, String, Swatch, &IniSection)> = Vec::new();
    for section in document.sections() {
        let Some((class, rest)) = section.name.split_once('.') else {
            continue;
        };
        if class.eq_ignore_ascii_case(PALETTE_CLASS) {
            if !is_record_id(rest) {
                report(section, StartProblem::BadName, diagnostics);
                continue;
            }
            report_unknown_keys(section, &[KEY_NAME, KEY_ORDER], diagnostics);
            let palette = Palette {
                id: rest.to_ascii_lowercase(),
                name: non_empty_value(section, KEY_NAME),
                swatches: Vec::new(),
            };
            palettes.push((read_order(section, diagnostics), palette));
        } else if class.eq_ignore_ascii_case(SWATCH_CLASS) {
            let ids = rest.split_once('.').filter(|(parent, id)| is_record_id(parent) && is_record_id(id));
            let Some((parent, id)) = ids else {
                report(section, StartProblem::BadName, diagnostics);
                continue;
            };
            report_unknown_keys(section, &[KEY_COLOR, KEY_NAME, KEY_ORDER], diagnostics);
            if non_empty_value(section, KEY_COLOR).is_none() {
                report(section, StartProblem::MissingKey { key: KEY_COLOR }, diagnostics);
                continue;
            }
            let parse = |value: &str| stored_colour(value).ok_or(EXPECTED_COLOUR);
            let Some((colour, _)) = read_value(section, KEY_COLOR, parse, "the swatch is not used", diagnostics)
            else {
                continue;
            };
            let swatch = Swatch {
                id: id.to_ascii_lowercase(),
                colour,
                name: non_empty_value(section, KEY_NAME),
            };
            swatches.push((read_order(section, diagnostics), parent.to_ascii_lowercase(), swatch, section));
        }
    }
    palettes.sort_by_key(|(order, _)| (order.is_none(), *order));
    swatches.sort_by_key(|(order, ..)| (order.is_none(), *order));
    let mut palettes: Vec<Palette> = palettes.into_iter().map(|(_, palette)| palette).collect();
    for (_, parent, swatch, section) in swatches {
        match palettes.iter_mut().find(|palette| palette.id == parent) {
            Some(palette) => palette.swatches.push(swatch),
            None => {
                let value = format!("{PALETTE_CLASS}.{parent}");
                report(section, StartProblem::BadParent { value }, diagnostics);
            }
        }
    }
    palettes
}

// ############
// # Starring #
// ############

/// The palette a first star makes.
const FAVOURITES_ID: &str = "favourites";

/// The operations that star `colour`, or take its star away. The first star
/// makes the palette real; a colour starred is one swatch at the palette's
/// end, and unstarring removes every swatch of that colour.
pub fn favourite_operations(palettes: &[Palette], colour: HexColour) -> Vec<StoreOperation> {
    let palette = palettes.first();
    let swatch_name = |palette: &str, swatch: &str| format!("{SWATCH_CLASS}.{palette}.{swatch}");
    if let Some(palette) = palette {
        let held: Vec<StoreOperation> = palette
            .swatches
            .iter()
            .filter(|swatch| swatch.colour == colour)
            .map(|swatch| StoreOperation::RemoveRecord { section: swatch_name(&palette.id, &swatch.id) })
            .collect();
        if !held.is_empty() {
            return held;
        }
    }
    let id = palette.map_or(FAVOURITES_ID, |palette| palette.id.as_str());
    let palette_section = format!("{PALETTE_CLASS}.{id}");
    let mut operations = Vec::new();
    if palette.is_none() {
        operations.push(StoreOperation::InsertRecord {
            section: palette_section.clone(),
            lines: vec![format!("[{palette_section}]")],
            after: None,
        });
    }
    let swatches = palette.map_or(&[][..], |palette| palette.swatches.as_slice());
    let section = swatch_name(id, &colour.canonical_text()[1..].to_ascii_lowercase());
    let after = swatches.last().map_or(palette_section, |last| swatch_name(id, &last.id));
    let lines = vec![
        format!("[{section}]"),
        format!("{KEY_COLOR} = {}", colour.canonical_text()),
        format!("{KEY_ORDER} = {}", swatches.len() + 1),
    ];
    operations.push(StoreOperation::InsertRecord { section, lines, after: Some(after) });
    operations
}

/// A record's order; one that does not read is reported and the record
/// keeps its place in the file.
fn read_order(section: &IniSection, diagnostics: &mut Vec<Diagnostic>) -> Option<u32> {
    let parse = |value: &str| value.parse::<u32>().map_err(|_| EXPECTED_ORDER);
    read_value(section, KEY_ORDER, parse, "the file's order", diagnostics).map(|(order, _)| order)
}

fn report(section: &IniSection, problem: StartProblem, diagnostics: &mut Vec<Diagnostic>) {
    let kind = DiagnosticKind::StartRecord {
        record: section.name.clone(),
        problem,
    };
    diagnostics.push(Diagnostic::new(section.line_number, kind));
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Palette, is_favourite_record, read_palettes, stored_colour};
    use crate::config::HexColour;
    use crate::config::decode::decode;
    use crate::config::diagnostic::{Diagnostic, DiagnosticKind};
    use crate::config::ini::parse;
    use crate::config::start::StartProblem;

    fn read(text: &str) -> (Vec<Palette>, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let document = parse(&decode(text.as_bytes()).unwrap(), &mut diagnostics);
        let palettes = read_palettes(&document, &mut diagnostics);
        (palettes, diagnostics)
    }

    #[test]
    fn a_stored_colour_is_hash_and_six_hex_digits_only() {
        let orange = HexColour { red: 0xF2, green: 0x8C, blue: 0x28 };
        assert_eq!(stored_colour("#F28C28"), Some(orange));
        assert_eq!(stored_colour(" #f28c28 "), Some(orange));
        for text in ["F28C28", "#F28C2", "#F28C288", "##F28C28", "#G28C28", "rgb(242 140 40)", ""] {
            assert_eq!(stored_colour(text), None, "{text:?}");
        }
        assert_eq!(orange.canonical_text(), "#F28C28");
    }

    #[test]
    fn palettes_and_their_swatches_read_in_order() {
        let (palettes, diagnostics) = read(
            "[palette.b]\nname = Night desk\norder = 2\n[palette.A]\norder = 1\n[palette.c]\n\
             [swatch.b.two]\ncolor = #3CC4D8\norder = 2\n[swatch.B.one]\ncolor = #f28c28\nname = Corridor orange\n\
             order = 1\n[swatch.b.loose]\ncolor = #15120E\n",
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let ids: Vec<&str> = palettes.iter().map(|palette| palette.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "c"]);
        let night = &palettes[1];
        assert_eq!(night.name.as_deref(), Some("Night desk"));
        assert_eq!(palettes[0].name, None);
        let colours: Vec<String> = night.swatches.iter().map(|swatch| swatch.colour.canonical_text()).collect();
        assert_eq!(colours, ["#F28C28", "#3CC4D8", "#15120E"]);
        assert_eq!(night.swatches[0].name.as_deref(), Some("Corridor orange"));
        assert_eq!(night.swatches[2].name, None);
    }

    #[test]
    fn a_swatch_that_does_not_read_is_left_out_and_reported() {
        let (palettes, diagnostics) = read(
            "[palette.a]\n[swatch.a.bad]\ncolor = F28C28\n[swatch.a.none]\nname = x\n[swatch.gone.x]\ncolor = #000000\n\
             [swatch.a]\ncolor = #000000\n[palette.no id]\n[swatch.a.ok]\ncolor = #FFFFFF\norder = first\n",
        );
        assert_eq!(palettes.len(), 1);
        let kept: Vec<&str> = palettes[0].swatches.iter().map(|swatch| swatch.id.as_str()).collect();
        assert_eq!(kept, ["ok"]);
        let problems: Vec<String> = diagnostics
            .iter()
            .map(|diagnostic| match &diagnostic.kind {
                DiagnosticKind::InvalidValue { key, .. } => format!("invalid {key}"),
                DiagnosticKind::StartRecord { problem: StartProblem::BadName, .. } => "bad name".to_owned(),
                DiagnosticKind::StartRecord { problem: StartProblem::MissingKey { key }, .. } => format!("no {key}"),
                DiagnosticKind::StartRecord { problem: StartProblem::BadParent { value }, .. } => value.clone(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(problems, ["invalid color", "no color", "bad name", "bad name", "invalid order", "palette.gone"]);
    }

    #[test]
    fn only_palettes_and_swatches_are_favourite_records() {
        assert!(is_favourite_record("palette.a") && is_favourite_record("SWATCH.a.b"));
        for name in ["palette", "picker", "palettes.a", "tile.a", "hexpick"] {
            assert!(!is_favourite_record(name), "{name}");
        }
    }
}
