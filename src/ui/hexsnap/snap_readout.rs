//! The plate that names what a capture would take: its name (a window's
//! title, a control's own name where UI Automation gives one, "Colour box",
//! "Area", "Display 2"), what kind of thing it is, and
//! its size in the screen's real pixels. It stands over the outline's
//! top-left corner, under the outline where the screen has no room above,
//! and inside the corner where there is room neither way or for a whole
//! screen, kept inside the screen.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, RenderContext};
use super::role_words::role_word;
use crate::screen_tools::{ElementKind, FoundElements, Selection, Taken};
use crate::ui::copy::{
    SNAP_ALL_SCREENS, SNAP_AREA, SNAP_COLOUR_BOX, SNAP_CONTROL, SNAP_DESKTOP, SNAP_DISPLAY, SNAP_KIND_AREA,
    SNAP_KIND_CONTROL, SNAP_KIND_SCREEN, SNAP_KIND_WINDOW, SNAP_SCREENS, SNAP_UNTITLED,
};
use crate::ui::instruments::placement::kept_inside;
use crate::ui::instruments::readout::{ReadoutLines, ReadoutRun, draw_readout, readout_size};

/// The plate's gap off the outline, and the room it leaves inside a corner.
const GAP: f32 = 10.0;

/// What the plate says about `selection`: its name, its kind and its size.
/// `titles` are the windows' titles by their place, `found` what UI
/// Automation found, whose names and roles name its controls; `screens` is
/// how many screens there are.
pub(super) fn readout_words(
    selection: &Selection,
    (titles, found): (&[String], Option<&FoundElements>),
    screens: usize,
    catalog: &Catalog,
) -> [String; 3] {
    let text = |key| catalog.text(key).to_owned();
    let given = |words: &str, key| if words.is_empty() { text(key) } else { words.to_owned() };
    let (name, kind) = match selection.taken {
        Taken::Window(place) => {
            let title = titles.get(place).filter(|title| !title.is_empty()).cloned();
            (title.unwrap_or_else(|| text(SNAP_UNTITLED)), text(SNAP_KIND_WINDOW))
        }
        Taken::Desktop => (text(SNAP_DESKTOP), text(SNAP_KIND_SCREEN)),
        Taken::Element(ElementKind::Automation(place)) => match found.and_then(|found| found.elements.get(place)) {
            Some(element) => (given(&element.name, SNAP_CONTROL), role_word(element, catalog)),
            None => (text(SNAP_CONTROL), text(SNAP_KIND_CONTROL)),
        },
        Taken::Element(ElementKind::Control) => (text(SNAP_CONTROL), text(SNAP_KIND_CONTROL)),
        Taken::Element(ElementKind::ColourBox) => (text(SNAP_COLOUR_BOX), text(SNAP_KIND_AREA)),
        Taken::Area => (text(SNAP_AREA), String::new()),
        Taken::Screen(place) => (catalog.fill(SNAP_DISPLAY, [&(place + 1).to_string()]), text(SNAP_KIND_SCREEN)),
        Taken::AllScreens => (text(SNAP_ALL_SCREENS), catalog.fill(SNAP_SCREENS, [&screens.to_string()])),
    };
    let area = selection.area;
    [name, kind, format!("{} x {}", area.right - area.left, area.bottom - area.top)]
}

/// The plate's top-left for a plate of `size` naming the outline at
/// `framed`, on a screen of `screen`, all in its DIPs; `inside` for a whole
/// screen.
pub(super) fn readout_origin(framed: LogicalRect, size: (f32, f32), screen: LogicalRect, inside: bool) -> LogicalPoint {
    let (width, height) = size;
    let above = framed.top - GAP - height;
    let below = framed.bottom + GAP;
    let origin = match (inside, above >= screen.top, below + height <= screen.bottom) {
        (false, true, _) => LogicalPoint { x: framed.left, y: above },
        (false, false, true) => LogicalPoint { x: framed.left, y: below },
        _ => LogicalPoint { x: framed.left + GAP, y: framed.top + GAP },
    };
    let size = crate::render::LogicalSize { width, height };
    kept_inside(origin, size, screen, 0.0)
}

/// Draw the plate naming `selection` at `framed`, on `screen`.
pub(super) fn draw_snap_readout(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    (words, framed, screen): ([String; 3], LogicalRect, LogicalRect),
    inside: bool,
) -> Result<LogicalRect, RenderError> {
    let [name, kind, size] = words;
    let mut line = vec![ReadoutRun { text: name, strong: true, ink: palette.text_primary }];
    if !kind.is_empty() {
        line.push(ReadoutRun { text: format!("  {kind}"), strong: false, ink: palette.text_secondary });
    }
    line.push(ReadoutRun { text: format!("  {size}"), strong: false, ink: palette.text_primary });
    let lines: ReadoutLines = vec![line];
    let plate = readout_size(context, &lines, style);
    let origin = readout_origin(framed, (plate.width, plate.height), screen, inside);
    draw_readout(context, (palette, style), &lines, origin)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{readout_origin, readout_words};
    use crate::locale::Catalog;
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::screen_tools::{ControlRole, ElementKind, FoundArea, FoundElements, Selection, Taken, VirtualRect};

    const SCREEN: LogicalRect = LogicalRect { left: 0.0, top: 0.0, right: 1280.0, bottom: 720.0 };

    fn selection(taken: Taken) -> Selection {
        Selection { area: VirtualRect { left: 10, top: 20, right: 310, bottom: 140 }, taken, trace: None, snapped: Vec::new() }
    }

    #[test]
    fn the_plate_names_what_is_taken_its_kind_and_its_real_pixels() {
        let english = Catalog::english();
        let titles = ["Notes - Writer".to_owned()];
        assert_eq!(readout_words(&selection(Taken::Window(0)), (&titles[..], None), 1, english), ["Notes - Writer", "window", "300 x 120"]);
        let unnamed = [String::new()];
        assert_eq!(readout_words(&selection(Taken::Window(0)), (&unnamed[..], None), 1, english)[0], "Untitled window");
        let colour_box = readout_words(&selection(Taken::Element(ElementKind::ColourBox)), (&titles[..], None), 1, english);
        assert_eq!(colour_box[..2], ["Colour box".to_owned(), "area".to_owned()]);
        assert_eq!(readout_words(&selection(Taken::Screen(1)), (&titles[..], None), 2, english)[0], "Display 2");
        assert_eq!(readout_words(&selection(Taken::AllScreens), (&titles[..], None), 2, english)[1], "2 screens");
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(readout_words(&selection(Taken::Area), (&titles[..], None), 1, french)[..2], ["Zone".to_owned(), String::new()]);
    }

    #[test]
    fn a_control_ui_automation_found_is_named_by_its_own_name_and_role() {
        let english = Catalog::english();
        let area = VirtualRect { left: 0, top: 0, right: 9, bottom: 9 };
        let (name, windows_role) = ("Get started".to_owned(), "Schaltfl\u{e4}che".to_owned());
        let named = FoundArea { area, name, role: Some(ControlRole::Button), windows_role };
        let blank = FoundArea { name: String::new(), role: None, windows_role: String::new(), ..named.clone() };
        let found = FoundElements { window: 7, elements: vec![named, blank] };
        let taken = |place| selection(Taken::Element(ElementKind::Automation(place)));
        assert_eq!(readout_words(&taken(0), (&[], Some(&found)), 1, english)[..2], ["Get started".to_owned(), "button".to_owned()]);
        assert_eq!(readout_words(&taken(1), (&[], Some(&found)), 1, english)[..2], ["Control".to_owned(), "control".to_owned()]);
        assert_eq!(readout_words(&taken(5), (&[], None), 1, english)[0], "Control", "an answer since replaced");
    }

    #[test]
    fn the_plate_stands_over_the_corner_under_the_outline_at_the_top_and_inside_a_whole_screen() {
        let size = (200.0, 22.0);
        let framed = LogicalRect { left: 100.0, top: 300.0, right: 500.0, bottom: 500.0 };
        assert_eq!(readout_origin(framed, size, SCREEN, false), LogicalPoint { x: 100.0, y: 268.0 });
        let at_top = LogicalRect { top: 20.0, ..framed };
        assert_eq!(readout_origin(at_top, size, SCREEN, false), LogicalPoint { x: 100.0, y: 510.0 });
        let whole = LogicalRect { left: 0.0, top: 0.0, right: 1280.0, bottom: 720.0 };
        assert_eq!(readout_origin(whole, size, SCREEN, false), LogicalPoint { x: 10.0, y: 10.0 }, "no room either way");
        assert_eq!(readout_origin(framed, size, SCREEN, true), LogicalPoint { x: 110.0, y: 310.0 });
        let right_edge = LogicalRect { left: 1200.0, ..framed };
        assert_eq!(readout_origin(right_edge, size, SCREEN, false).x, 1080.0, "kept inside the screen");
    }
}
