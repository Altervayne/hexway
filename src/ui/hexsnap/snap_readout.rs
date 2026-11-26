//! The plate that names what a capture would take, in its screen's real
//! pixels. A window gives its title and size, a control UI Automation named
//! its role, its name and size, a box or an unnamed control its size alone,
//! a drawn area "Area" and its size, and a screen its name, its kind and
//! size. It stands over the outline's top-left corner, under the outline
//! where the strip above holds the element's label or the screen has no
//! room above, and inside the corner where there is room neither way or for
//! a whole screen, kept inside the screen.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::InstrumentPalette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, RenderContext};
use super::role_words::role_word;
use crate::screen_tools::{ElementKind, FoundElements, Selection, Taken};
use crate::ui::copy::{
    SNAP_ALL_SCREENS, SNAP_AREA, SNAP_DESKTOP, SNAP_DISPLAY, SNAP_KIND_SCREEN, SNAP_SCREENS, SNAP_UNTITLED,
};
use crate::ui::instruments::placement::kept_inside;
use crate::ui::instruments::readout::{ReadoutLines, ReadoutRun, draw_readout, readout_size};

/// The plate's gap off the outline, and the room it leaves inside a corner.
const GAP: f32 = 10.0;

/// What the plate says, in its order: a named control's role, the name, the
/// kind of thing, the size. Any but the size may be empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PlateWords {
    pub(super) role: String,
    pub(super) name: String,
    pub(super) kind: String,
    pub(super) size: String,
}

/// Where the plate stands against its outline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlatePlace {
    /// Over the outline, under it where there is no room.
    Above,
    /// Under the outline, over it where there is no room: the strip above
    /// holds the element's label.
    Below,
    /// Inside the outline's corner: a whole screen.
    Inside,
}

/// What the plate says about `selection`. `titles` are the windows' titles
/// by their place, `found` what UI Automation found, whose names and roles
/// name its controls; `screens` is how many screens there are.
pub(super) fn readout_words(
    selection: &Selection,
    (titles, found): (&[String], Option<&FoundElements>),
    screens: usize,
    catalog: &Catalog,
) -> PlateWords {
    let text = |key| catalog.text(key).to_owned();
    let (role, name, kind) = match selection.taken {
        Taken::Window(place) => {
            let title = titles.get(place).filter(|title| !title.is_empty()).cloned();
            (String::new(), title.unwrap_or_else(|| text(SNAP_UNTITLED)), String::new())
        }
        Taken::Desktop => (String::new(), text(SNAP_DESKTOP), text(SNAP_KIND_SCREEN)),
        Taken::Element(ElementKind::Automation(place)) => match found.and_then(|found| found.elements.get(place)) {
            Some(element) if !element.name.is_empty() => (role_word(element, catalog), element.name.clone(), String::new()),
            _ => Default::default(),
        },
        Taken::Element(ElementKind::Control | ElementKind::VisualBox) => Default::default(),
        Taken::Area => (String::new(), text(SNAP_AREA), String::new()),
        Taken::Screen(place) => (String::new(), catalog.fill(SNAP_DISPLAY, [&(place + 1).to_string()]), text(SNAP_KIND_SCREEN)),
        Taken::AllScreens => (String::new(), text(SNAP_ALL_SCREENS), catalog.fill(SNAP_SCREENS, [&screens.to_string()])),
    };
    let area = selection.area;
    PlateWords { role, name, kind, size: format!("{} x {}", area.right - area.left, area.bottom - area.top) }
}

/// Where the plate naming `selection` stands.
pub(super) fn plate_place(selection: &Selection) -> PlatePlace {
    match selection.taken {
        Taken::Screen(_) | Taken::AllScreens => PlatePlace::Inside,
        _ if selection.label_above => PlatePlace::Below,
        _ => PlatePlace::Above,
    }
}

/// The plate's top-left for a plate of `size` naming the outline at
/// `framed`, on a screen of `screen`, all in its DIPs, at `place`.
pub(super) fn readout_origin(framed: LogicalRect, size: (f32, f32), screen: LogicalRect, place: PlatePlace) -> LogicalPoint {
    let (width, height) = size;
    let above = framed.top - GAP - height;
    let below = framed.bottom + GAP;
    let (above_fits, below_fits) = (above >= screen.top, below + height <= screen.bottom);
    let origin = match (place, above_fits, below_fits) {
        (PlatePlace::Above, true, _) | (PlatePlace::Below, true, false) => LogicalPoint { x: framed.left, y: above },
        (PlatePlace::Above | PlatePlace::Below, _, true) => LogicalPoint { x: framed.left, y: below },
        _ => LogicalPoint { x: framed.left + GAP, y: framed.top + GAP },
    };
    let size = crate::render::LogicalSize { width, height };
    kept_inside(origin, size, screen, 0.0)
}

/// Draw the plate naming `selection` at `framed`, on `screen`, at `place`.
pub(super) fn draw_snap_readout(
    context: &mut RenderContext<'_>,
    (palette, style): (&InstrumentPalette, BarStyle),
    (words, framed, screen): (PlateWords, LogicalRect, LogicalRect),
    place: PlatePlace,
) -> Result<LogicalRect, RenderError> {
    let PlateWords { role, name, kind, size } = words;
    let runs = [(role, false, palette.text_secondary), (name, true, palette.text_primary), (kind, false, palette.text_secondary)];
    let mut line: Vec<ReadoutRun> = Vec::with_capacity(4);
    for (text, strong, ink) in runs.into_iter().chain([(size, false, palette.text_primary)]) {
        if !text.is_empty() {
            let text = if line.is_empty() { text } else { format!("  {text}") };
            line.push(ReadoutRun { text, strong, ink });
        }
    }
    let lines: ReadoutLines = vec![line];
    let plate = readout_size(context, &lines, style);
    let origin = readout_origin(framed, (plate.width, plate.height), screen, place);
    draw_readout(context, (palette, style), &lines, origin)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PlatePlace, PlateWords, plate_place, readout_origin, readout_words};
    use crate::locale::Catalog;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::screen_tools::{ControlRole, ElementKind, FoundArea, FoundElements, Selection, Taken, VirtualRect};

    const SCREEN: LogicalRect = LogicalRect { left: 0.0, top: 0.0, right: 1280.0, bottom: 720.0 };

    fn selection(taken: Taken) -> Selection {
        let area = VirtualRect { left: 10, top: 20, right: 310, bottom: 140 };
        Selection { area, taken, trace: None, snapped: Vec::new(), label_above: false }
    }

    fn plate(role: &str, name: &str, kind: &str) -> PlateWords {
        PlateWords { role: role.to_owned(), name: name.to_owned(), kind: kind.to_owned(), size: "300 x 120".to_owned() }
    }

    #[test]
    fn a_window_gives_its_title_a_box_its_size_and_a_drawn_area_its_word_in_both_languages() {
        let (english, french) = (Catalog::english(), Catalog::bundled("fr").expect("bundled"));
        let titles = ["Notes - Writer".to_owned()];
        let words = |taken, screens, catalog| readout_words(&selection(taken), (&titles[..], None), screens, catalog);
        assert_eq!(words(Taken::Window(0), 1, english), plate("", "Notes - Writer", ""), "the title and the size");
        let unnamed = [String::new()];
        assert_eq!(readout_words(&selection(Taken::Window(0)), (&unnamed[..], None), 1, french).name, "Fen\u{ea}tre sans titre");
        for catalog in [english, french] {
            assert_eq!(words(Taken::Element(ElementKind::VisualBox), 1, catalog), plate("", "", ""), "a box: its size alone");
            assert_eq!(words(Taken::Element(ElementKind::Control), 1, catalog), plate("", "", ""), "a child window: its size alone");
        }
        assert_eq!(words(Taken::Area, 1, english), plate("", "Area", ""));
        assert_eq!(words(Taken::Area, 1, french), plate("", "Zone", ""));
        assert_eq!(words(Taken::Screen(1), 2, english).name, "Display 2");
        assert_eq!(words(Taken::AllScreens, 2, english).kind, "2 screens");
    }

    #[test]
    fn a_control_ui_automation_named_gives_its_role_its_name_and_its_size() {
        let (english, french) = (Catalog::english(), Catalog::bundled("fr").expect("bundled"));
        let area = VirtualRect { left: 0, top: 0, right: 9, bottom: 9 };
        let (name, windows_role) = ("Palette name".to_owned(), "edit".to_owned());
        let named = FoundArea { area, name, role: Some(ControlRole::TextField), windows_role };
        let blank = FoundArea { name: String::new(), ..named.clone() };
        let found = FoundElements { window: 7, elements: vec![named, blank] };
        let taken = |place| selection(Taken::Element(ElementKind::Automation(place)));
        assert_eq!(readout_words(&taken(0), (&[], Some(&found)), 1, english), plate("text field", "Palette name", ""));
        assert_eq!(readout_words(&taken(0), (&[], Some(&found)), 1, french), plate("champ de texte", "Palette name", ""));
        assert_eq!(readout_words(&taken(1), (&[], Some(&found)), 1, english), plate("", "", ""), "no name: the size alone");
        assert_eq!(readout_words(&taken(5), (&[], None), 1, english), plate("", "", ""), "an answer since replaced");
    }

    #[test]
    fn the_plate_stands_over_the_corner_under_it_below_a_label_or_at_the_top_and_inside_a_whole_screen() {
        let size = (200.0, 22.0);
        let framed = LogicalRect { left: 100.0, top: 300.0, right: 500.0, bottom: 500.0 };
        let (over, under) = (LogicalPoint { x: 100.0, y: 268.0 }, LogicalPoint { x: 100.0, y: 510.0 });
        assert_eq!(readout_origin(framed, size, SCREEN, PlatePlace::Above), over);
        assert_eq!(readout_origin(framed, size, SCREEN, PlatePlace::Below), under, "the strip above holds the label");
        let at_top = LogicalRect { top: 20.0, ..framed };
        assert_eq!(readout_origin(at_top, size, SCREEN, PlatePlace::Above), LogicalPoint { x: 100.0, y: 510.0 });
        let at_bottom = LogicalRect { top: 300.0, bottom: 700.0, ..framed };
        assert_eq!(readout_origin(at_bottom, size, SCREEN, PlatePlace::Below), over, "no room under: over it after all");
        let whole = LogicalRect { left: 0.0, top: 0.0, right: 1280.0, bottom: 720.0 };
        assert_eq!(readout_origin(whole, size, SCREEN, PlatePlace::Above), LogicalPoint { x: 10.0, y: 10.0 }, "no room either way");
        assert_eq!(readout_origin(framed, size, SCREEN, PlatePlace::Inside), LogicalPoint { x: 110.0, y: 310.0 });
        let right_edge = LogicalRect { left: 1200.0, ..framed };
        assert_eq!(readout_origin(right_edge, size, SCREEN, PlatePlace::Above).x, 1080.0, "kept inside the screen");
        let labelled = Selection { label_above: true, ..selection(Taken::Element(ElementKind::VisualBox)) };
        assert_eq!((plate_place(&labelled), plate_place(&selection(Taken::Window(0)))), (PlatePlace::Below, PlatePlace::Above));
        assert_eq!(plate_place(&selection(Taken::Screen(0))), PlatePlace::Inside);
    }
}
