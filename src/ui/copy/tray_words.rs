//! The tray's own words: the chevron's card, the lines a tray icon's card
//! adds under the app's own tooltip, Hexway's menu for an icon, the hidden
//! icons' face, and the line a move announces. An app's tooltip and name
//! are values, shown as the app wrote them, never words here.

// -- Crate Imports --
use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey};
use crate::ui::copy::ShownText;

/// The chevron's card, and with balloons from hidden icons nobody has seen.
/// {count}: how many, 1 or more.
pub const SHOW_HIDDEN_ICONS: TextKey = TextKey::new("shell.tray_chevron");
pub const SHOW_HIDDEN_UNREAD: PluralKey<0> = PluralKey::new("shell.tray_chevron_unread", []);
/// Under an icon's tooltip when its app runs as administrator and refused
/// the click.
pub const TRAY_ELEVATED: TextKey = TextKey::new("shell.tray_elevated");
/// An icon whose picture never read. {name}: its tooltip's first line.
pub const TRAY_UNREADABLE: TemplateKey<1> = TemplateKey::new("shell.tray_unreadable", ["name"]);
pub const TRAY_UNREADABLE_UNNAMED: TextKey = TextKey::new("shell.tray_unreadable_unnamed");
/// Hexway's own menu for an icon, on Shift+right-click.
pub const TRAY_SHOW_ON_BAR: TextKey = TextKey::new("shell.tray_show_on_bar");
pub const TRAY_MOVE_HIDDEN: TextKey = TextKey::new("shell.tray_move_hidden");
pub const TRAY_SETTINGS: TextKey = TextKey::new("shell.tray_settings");
/// The hidden icons' face: its foot's short link, and with none hidden.
pub const TRAY_SETTINGS_SHORT: TextKey = TextKey::new("shell.tray_settings_short");
pub const TRAY_NO_HIDDEN: TextKey = TextKey::new("shell.tray_no_hidden");
/// The face opened from the keyboard: its two sections, its filter's hint,
/// and what it says with nothing to show. {query}: what was typed.
pub const TRAY_ON_THE_BAR: TextKey = TextKey::new("shell.tray_on_the_bar");
pub const TRAY_HIDDEN_ICONS: TextKey = TextKey::new("shell.tray_hidden_icons");
pub const TRAY_FILTER_HINT: TextKey = TextKey::new("shell.tray_filter_hint");
pub const TRAY_NO_MATCH: TemplateKey<1> = TemplateKey::new("shell.tray_no_match", ["query"]);
pub const TRAY_NO_ICONS: TextKey = TextKey::new("shell.tray_no_icons");
/// The run chip's line after a move. {app}: the icon's tooltip's first line.
pub const TRAY_MOVED_TO_BAR: TemplateKey<1> = TemplateKey::new("shell.tray_moved_bar", ["app"]);
pub const TRAY_MOVED_TO_HIDDEN: TemplateKey<1> = TemplateKey::new("shell.tray_moved_hidden", ["app"]);

/// The chevron's card: with `unread` balloons waiting from hidden icons, it
/// says how many.
pub fn chevron_lines(unread: usize, catalog: &Catalog) -> Vec<String> {
    vec![if unread == 0 {
        catalog.text(SHOW_HIDDEN_ICONS).to_owned()
    } else {
        crate::ui::copy::Phrase::counted(SHOW_HIDDEN_UNREAD, unread).render(catalog)
    }]
}

/// A tray icon's card: its app's tooltip as written, then what Hexway adds:
/// that its picture never read, and that its app refused the click.
pub fn tray_icon_lines(tip: &[ShownText], unreadable: bool, refused: bool, catalog: &Catalog) -> Vec<String> {
    let mut lines: Vec<String> = tip.iter().map(|line| line.as_str().to_owned()).collect();
    if unreadable {
        let line = match tip.first() {
            Some(name) => catalog.fill(TRAY_UNREADABLE, [name.as_str()]),
            None => catalog.text(TRAY_UNREADABLE_UNNAMED).to_owned(),
        };
        match lines.first_mut() {
            Some(first) => *first = line,
            None => lines.push(line),
        }
    }
    if refused {
        lines.push(catalog.text(TRAY_ELEVATED).to_owned());
    }
    lines
}

/// The name a move's line gives an icon: its tooltip's first line.
pub fn tray_icon_name(tip: &[ShownText]) -> String {
    tip.first().map(|line| line.as_str().to_owned()).unwrap_or_default()
}
