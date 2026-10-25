//! The tray's own words: the chevron's card, the lines a tray icon's card
//! adds under the app's own tooltip, Hexway's menu for an icon, the hidden
//! icons' face, the line a move announces, and the fixed names of Windows'
//! own icons. An app's tooltip and name are values, shown as the app wrote
//! them, never words here.

// -- Crate Imports --
use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey};
use crate::tray::WindowsIcon;
use crate::ui::copy::ShownText;

/// The chevron's card, and with balloons from hidden icons nobody has seen.
/// {count}: how many, 1 or more.
pub const SHOW_HIDDEN_ICONS: TextKey = TextKey::new("shell.tray_chevron");
pub const SHOW_HIDDEN_UNREAD: PluralKey<0> = PluralKey::new("shell.tray_chevron_unread", []);
/// Under an icon's tooltip when its app runs as administrator and refused
/// the click.
pub const TRAY_ELEVATED: TextKey = TextKey::new("shell.tray_elevated");
/// An icon whose picture never read. {name}: the icon's name.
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
/// The run chip's line after a move. {app}: the icon's name.
pub const TRAY_MOVED_TO_BAR: TemplateKey<1> = TemplateKey::new("shell.tray_moved_bar", ["app"]);
pub const TRAY_MOVED_TO_HIDDEN: TemplateKey<1> = TemplateKey::new("shell.tray_moved_hidden", ["app"]);
/// The line after an icon goes back to its default place, and the menu row
/// that sends it there.
pub const TRAY_MOVED_DEFAULT: TemplateKey<1> = TemplateKey::new("shell.tray_moved_default", ["app"]);
pub const TRAY_USE_DEFAULT: TextKey = TextKey::new("shell.tray_use_default");
/// The fixed names of Windows' own icons Hexway shows its own of.
const TRAY_WINDOWS_VOLUME: TextKey = TextKey::new("shell.tray_windows_volume");
const TRAY_WINDOWS_NETWORK: TextKey = TextKey::new("shell.tray_windows_network");
const TRAY_WINDOWS_BATTERY: TextKey = TextKey::new("shell.tray_windows_battery");
const TRAY_WINDOWS_LOCATION: TextKey = TextKey::new("shell.tray_windows_location");
const TRAY_WINDOWS_MICROPHONE: TextKey = TextKey::new("shell.tray_windows_microphone");

/// The name a Windows icon goes by wherever a tray icon is named.
pub fn windows_icon_name(icon: WindowsIcon) -> TextKey {
    match icon {
        WindowsIcon::Volume => TRAY_WINDOWS_VOLUME,
        WindowsIcon::Network => TRAY_WINDOWS_NETWORK,
        WindowsIcon::Battery => TRAY_WINDOWS_BATTERY,
        WindowsIcon::Location => TRAY_WINDOWS_LOCATION,
        WindowsIcon::Microphone => TRAY_WINDOWS_MICROPHONE,
    }
}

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
/// that the picture of the icon named `name` never read, and that its app
/// refused the click.
pub fn tray_icon_lines(name: &str, tip: &[ShownText], unreadable: bool, refused: bool, catalog: &Catalog) -> Vec<String> {
    let mut lines: Vec<String> = tip.iter().map(|line| line.as_str().to_owned()).collect();
    if unreadable {
        let line = match name {
            "" => catalog.text(TRAY_UNREADABLE_UNNAMED).to_owned(),
            name => catalog.fill(TRAY_UNREADABLE, [name]),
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

/// An app's icon's name: its tooltip's first line. One of Windows' own goes
/// by `windows_icon_name` instead.
pub fn tray_icon_name(tip: &[ShownText]) -> String {
    tip.first().map(|line| line.as_str().to_owned()).unwrap_or_default()
}
