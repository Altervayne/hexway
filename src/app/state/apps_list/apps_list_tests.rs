//! All apps' order: an accented name sorts with its plain letter, and names
//! that fold alike still sort the same way every time. A list is news only when
//! it differs from the one held.

// -- Crate Imports --
use super::{InstalledApps, sort_apps};
use crate::platform::InstalledApp;

fn app(display_name: &str, parsing_name: &str) -> InstalledApp {
    InstalledApp {
        display_name: display_name.to_owned(),
        parsing_name: parsing_name.to_owned(),
        app_user_model_id: None,
        link_target: None,
    }
}

#[test]
fn accented_names_sort_with_their_letter_and_ties_break_by_name() {
    let mut list = vec![
        app("Zoom", "z"),
        app("\u{c9}diteur du Registre", "regedit"),
        app("editeur", "b"),
        app("Editeur", "a"),
        app("Calculatrice", "calc"),
    ];
    sort_apps(&mut list);
    let names: Vec<&str> = list.iter().map(|app| app.display_name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Calculatrice",
            "Editeur",
            "editeur",
            "\u{c9}diteur du Registre",
            "Zoom"
        ]
    );
}

#[test]
fn only_a_list_that_differs_from_the_one_held_says_something_new() {
    let app = |name: &str| app(name, name);
    let mut held = InstalledApps::default();
    assert!(held.hold(Vec::new()), "the first says which apps are gone, even when it is empty");
    assert!(held.hold(vec![app("Notes")]) && !held.hold(vec![app("Notes")]));
    assert!(held.hold(vec![app("Notes"), app("Paint")]));
}
