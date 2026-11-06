//! The Converter group of the Keyboard page: its five keys in the order the
//! converter's hint row shows them, each with its label and its help in both
//! languages, under a heading of its own and the line that says when they
//! work.

// -- Crate Imports --
use super::entry::{entries, heading_of, row_id_of, words_of};
use super::line::{LineSource, ListGroup};
use crate::locale::Catalog;
use crate::ui::settings::test_model::model;

const IDS: [&str; 5] = ["converter.close", "converter.copy", "converter.swap", "converter.category", "converter.search"];

#[test]
fn the_converter_group_lists_its_five_keys_with_their_words_in_both_languages() {
    let model = model();
    let lines: Vec<(usize, &str)> = model
        .shortcuts
        .lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.group == ListGroup::Converter)
        .filter_map(|(index, line)| match &line.source {
            LineSource::Table(id) => Some((index, *id)),
            _ => None,
        })
        .collect();
    assert_eq!(lines.iter().map(|(_, id)| *id).collect::<Vec<_>>(), IDS);
    let english = [
        ("Close the converter", "Closes the unit list first, then empties the search, then the window."),
        ("Copy the result", "On the Colour and Number bases pages, copies the code of the row."),
        ("Swap the units", "Built into Hexway."),
        ("Previous or next category", "Built into Hexway."),
        ("Search categories and units", "Built into Hexway."),
    ];
    let french = [
        ("Fermer le convertisseur", "Ferme d'abord la liste des unit\u{e9}s, puis vide la recherche, puis la fen\u{ea}tre."),
        ("Copier le r\u{e9}sultat", "Sur les pages Couleur et Bases num\u{e9}riques, copie le code de la ligne."),
        ("Inverser les unit\u{e9}s", "Int\u{e9}gr\u{e9} \u{e0} Hexway."),
        ("Cat\u{e9}gorie pr\u{e9}c\u{e9}dente ou suivante", "Int\u{e9}gr\u{e9} \u{e0} Hexway."),
        ("Chercher une cat\u{e9}gorie ou une unit\u{e9}", "Int\u{e9}gr\u{e9} \u{e0} Hexway."),
    ];
    for (tag, heading, words) in [("en", "Converter", english), ("fr", "Convertisseur", french)] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        assert_eq!(catalog.text(heading_of(ListGroup::Converter)), heading, "{tag}");
        for ((index, id), (label, help)) in lines.iter().zip(words) {
            assert_eq!(words_of(&model, row_id_of(&model, *index), catalog), (label.to_owned(), help.to_owned()), "{tag} {id}");
        }
        let converter = entries(&model, catalog).into_iter().filter(|entry| entry.group == ListGroup::Converter);
        assert!(converter.clone().count() == 5 && converter.into_iter().all(|entry| entry.open), "{tag}: heard while the window is open");
    }
}
