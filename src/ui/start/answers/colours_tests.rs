//! Colour answers: one row per other format, the alpha rules, the CMYK
//! note, the bounds, and code in every language.

// -- Crate Imports --
use super::colour_answers;
use crate::locale::Catalog;

/// Each row's label and value.
fn rows(query: &str) -> Vec<(String, String)> {
    colour_answers(query, Catalog::english())
        .into_iter()
        .map(|(answer, _)| (answer.echo, answer.value))
        .collect()
}

fn values(query: &str) -> Vec<String> {
    rows(query).into_iter().map(|(_, value)| value).collect()
}

#[test]
fn a_hex_colour_answers_in_every_other_format() {
    assert_eq!(
        values("#F28C28"),
        ["rgb(242, 140, 40)", "hsl(30, 89%, 55%)", "hsv(30, 83%, 95%)", "cmyk(0%, 42%, 83%, 5%)"]
    );
}

#[test]
fn each_format_answers_in_all_the_others() {
    assert_eq!(
        values("rgb(242, 140, 40)"),
        ["#F28C28", "hsl(30, 89%, 55%)", "hsv(30, 83%, 95%)", "cmyk(0%, 42%, 83%, 5%)"]
    );
    assert_eq!(
        values("hsl(0, 100%, 50%)"),
        ["#FF0000", "rgb(255, 0, 0)", "hsv(0, 100%, 100%)", "cmyk(0%, 100%, 100%, 0%)"]
    );
    assert_eq!(
        values("HSV(0, 100%, 100%)"),
        ["#FF0000", "rgb(255, 0, 0)", "hsl(0, 100%, 50%)", "cmyk(0%, 100%, 100%, 0%)"]
    );
    assert_eq!(
        values("cmyk(0%, 100%, 100%, 0%)"),
        ["#FF0000", "rgb(255, 0, 0)", "hsl(0, 100%, 50%)", "hsv(0, 100%, 100%)"]
    );
}

#[test]
fn alpha_adds_the_rgba_row_and_the_hex_digits() {
    assert_eq!(
        values("#F28C2880"),
        ["rgb(242, 140, 40)", "rgba(242, 140, 40, 0.5)", "hsla(30, 89%, 55%, 0.5)", "hsv(30, 83%, 95%)", "cmyk(0%, 42%, 83%, 5%)"]
    );
    assert_eq!(
        values("rgba(242, 140, 40, 0.5)"),
        ["#F28C2880", "hsla(30, 89%, 55%, 0.5)", "hsv(30, 83%, 95%)", "cmyk(0%, 42%, 83%, 5%)"]
    );
    assert_eq!(values("rgb(242 140 40 / 50%)")[0], "#F28C2880", "a percentage alpha");
    assert_eq!(values("rgba(242, 140, 40, 0)")[0], "#F28C2800", "a clear colour keeps its channels");
    let opaque_typed = values("#F28C28FF");
    assert!(opaque_typed.contains(&"rgba(242, 140, 40, 1)".to_owned()), "alpha typed, so shown");
    assert!(!values("#F28C28").iter().any(|value| value.starts_with("rgba")));
}

#[test]
fn the_swatch_carries_the_alpha() {
    let swatches = |query: &str| {
        colour_answers(query, Catalog::english()).into_iter().map(|(answer, _)| answer.swatch).collect::<Vec<_>>()
    };
    assert!(swatches("#F28C2880").iter().all(|swatch| *swatch == Some((242, 140, 40, 128))));
    assert!(swatches("#F28C28").iter().all(|swatch| *swatch == Some((242, 140, 40, 255))));
    assert!(swatches("rgba(242, 140, 40, 0)").iter().all(|swatch| *swatch == Some((242, 140, 40, 0))));
}

#[test]
fn only_the_cmyk_line_carries_the_note() {
    let found = colour_answers("#000", Catalog::english());
    for (answer, note) in &found {
        assert_eq!(note.is_some(), answer.value.starts_with("cmyk"), "{}", answer.echo);
    }
    let (card, _) = &found[0];
    assert_eq!((card.echo.as_str(), card.value.as_str()), ("RGB =", "rgb(0, 0, 0)"));
    let (last, note) = found.last().expect("a CMYK line");
    assert_eq!(last.value, "cmyk(0%, 0%, 0%, 100%)");
    assert_eq!(Catalog::english().text(note.expect("a note")), "approximate, no printer profile");
}

#[test]
fn french_answers_in_code_with_its_own_note() {
    let catalog = Catalog::bundled("fr").expect("bundled");
    let found = colour_answers("#F28C28", catalog);
    let values: Vec<&str> = found.iter().map(|(answer, _)| answer.value.as_str()).collect();
    assert_eq!(values, ["rgb(242, 140, 40)", "hsl(30, 89%, 55%)", "hsv(30, 83%, 95%)", "cmyk(0%, 42%, 83%, 5%)"]);
    assert_eq!(catalog.text(found[3].1.expect("a note")), "approx., sans profil d'impression");
}

#[test]
fn text_that_is_not_a_colour_has_no_rows() {
    for query in ["", "   ", "#12", "rgb(256, 0, 0)", "cmyk(0, 0, 0)", "hsv(1, 2%, 3%, 0.5)", "red", "10 km in mi"] {
        assert!(rows(query).is_empty(), "{query}");
    }
}

#[test]
fn a_huge_or_overlong_query_has_no_rows() {
    let huge = format!("hsl({}, 50%, 50%)", "9".repeat(310));
    assert!(rows(&huge).is_empty(), "a hue past a float's range is no number");
    let long = format!("rgb(1, 2, 3){}", " ".repeat(200));
    assert!(!rows(long.trim()).is_empty());
    let padded = format!("rgb({}1, 2, 3)", " ".repeat(200));
    assert!(rows(&padded).is_empty(), "past the length every answer is bounded to");
}

#[test]
fn a_grey_stays_exactly_grey_whatever_hue_was_typed() {
    assert_eq!(values("hsl(240, 0%, 50%)")[0], "#808080");
    assert_eq!(values("hsv(200, 0%, 30%)")[0], "#4D4D4D");
    assert_eq!(values("hsl(120, 100%, 100%)")[0], "#FFFFFF");
    assert_eq!(values("hsl(33, 100%, 0%)")[0], "#000000");
}
