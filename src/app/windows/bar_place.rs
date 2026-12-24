//! Which bar lists a window, and the names a slot shows. A bar lists the
//! windows on its own screen by default; a window on a screen that has no bar
//! goes to the main bar, so nothing on a second screen vanishes from Hexway.
//! Names: an installed app's own, a pin's label, else the program's file name.

// -- Crate Imports --
use crate::config::{PinRecord, TileTarget, WindowScope};
use crate::ui::IconOf;

/// Where one bar sits among the bars.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct BarPlace<'place> {
    /// The bar's own screen, by device name.
    pub(in crate::app) screen: &'place str,
    /// The main bar's screen.
    pub(in crate::app) main: &'place str,
    /// Every screen that has a bar.
    pub(in crate::app) bar_screens: &'place [String],
    pub(in crate::app) scope: WindowScope,
}

impl BarPlace<'_> {
    pub(in crate::app) fn is_main(&self) -> bool {
        self.screen.eq_ignore_ascii_case(self.main)
    }

    /// Whether this bar lists a window on the screen `window_screen`.
    pub(in crate::app) fn lists(&self, window_screen: Option<&str>) -> bool {
        let screen = window_screen.unwrap_or("");
        let barless = !self
            .bar_screens
            .iter()
            .any(|bar_screen| bar_screen.eq_ignore_ascii_case(screen));
        let own = screen.eq_ignore_ascii_case(self.screen);
        match self.scope {
            WindowScope::AllScreens => true,
            WindowScope::ThisScreen => own || (self.is_main() && barless),
            WindowScope::MainAndThis => {
                own || screen.eq_ignore_ascii_case(self.main) || (self.is_main() && barless)
            }
        }
    }

    /// Whether this bar shows the pins.
    pub(in crate::app) fn shows_pins(&self, show_pins: bool) -> bool {
        show_pins && (self.is_main() || self.scope == WindowScope::AllScreens)
    }
}

/// A program's file name without its extension.
pub(in crate::app) fn program_name(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    file.rsplit_once('.')
        .map_or(file, |(stem, _)| stem)
        .to_owned()
}

/// The first letter or digit of a name, in upper case.
pub(in crate::app) fn initial_of(name: &str) -> char {
    name.chars()
        .find(|character| character.is_alphanumeric())
        .and_then(|character| character.to_uppercase().next())
        .unwrap_or('?')
}

/// A pin's name when no app names it: its label, else its file's name.
pub(in crate::app) fn pin_name(pin: &PinRecord) -> String {
    if let Some(label) = &pin.label {
        return label.clone();
    }
    target_name(&pin.target)
}

/// The name an app or a program has when nothing names it: its file's.
pub(in crate::app) fn target_name(target: &TileTarget) -> String {
    match target {
        TileTarget::App(name) | TileTarget::Path(name) => program_name(name),
        _ => String::new(),
    }
}

/// A pin's icon: its app's, or its program's.
pub(in crate::app) fn pin_icon(pin: &PinRecord) -> IconOf {
    target_icon(&pin.target)
}

/// The icon of an app or a program.
pub(in crate::app) fn target_icon(target: &TileTarget) -> IconOf {
    match target {
        TileTarget::App(name) => IconOf::App(name.clone()),
        TileTarget::Path(path) => IconOf::Path(path.clone()),
        _ => IconOf::Path(String::new()),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarPlace, program_name};
    use crate::config::WindowScope;

    const MAIN: &str = "\\\\.\\DISPLAY1";
    const SECOND: &str = "\\\\.\\DISPLAY2";
    const BARLESS: &str = "\\\\.\\DISPLAY3";

    fn place<'a>(screen: &'a str, bars: &'a [String], scope: WindowScope) -> BarPlace<'a> {
        BarPlace {
            screen,
            main: MAIN,
            bar_screens: bars,
            scope,
        }
    }

    #[test]
    fn a_window_on_a_screen_with_no_bar_goes_to_the_main_bar_only() {
        let bars = vec![MAIN.to_owned(), SECOND.to_owned()];
        let main = place(MAIN, &bars, WindowScope::ThisScreen);
        let second = place(SECOND, &bars, WindowScope::ThisScreen);
        assert!(main.lists(Some(BARLESS)));
        assert!(!second.lists(Some(BARLESS)));
        assert!(second.lists(Some("\\\\.\\display2")));
        assert!(!second.lists(Some(MAIN)));
        assert!(
            main.lists(None),
            "a window whose screen is unknown is not lost"
        );
    }

    #[test]
    fn the_wider_scopes_list_more_and_pins_show_on_the_main_bar() {
        let bars = vec![MAIN.to_owned(), SECOND.to_owned()];
        assert!(place(SECOND, &bars, WindowScope::AllScreens).lists(Some(MAIN)));
        assert!(place(SECOND, &bars, WindowScope::MainAndThis).lists(Some(MAIN)));
        assert!(!place(SECOND, &bars, WindowScope::MainAndThis).lists(Some(BARLESS)));
        assert!(place(MAIN, &bars, WindowScope::ThisScreen).shows_pins(true));
        assert!(!place(SECOND, &bars, WindowScope::ThisScreen).shows_pins(true));
        assert!(place(SECOND, &bars, WindowScope::AllScreens).shows_pins(true));
    }

    #[test]
    fn a_program_name_is_its_file_without_the_extension() {
        assert_eq!(program_name("C:\\Tools\\Paint.NET.exe"), "Paint.NET");
        assert_eq!(program_name("notepad"), "notepad");
    }
}
