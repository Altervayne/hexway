//! The words of the shell's own elements: the Notifications element and its
//! card, Quiet mode and Focus in its menu and on the run chip, and Hexway's
//! indicators. An app's name is a value, shown only when the person asked
//! for names, never a word here.

// -- Crate Imports --
use crate::locale::{Catalog, PluralKey, TemplateKey, TextKey};
use crate::ui::status::{IndicatorKind, IndicatorsShown, LanguageShown, QuietShown};

/// The element's card and its Wide row with nothing on.
pub const NOTIFICATIONS: TextKey = TextKey::new("shell.notifications");
/// The History element's name, in its Wide row.
pub const HISTORY: TextKey = TextKey::new("shell.history");
/// While Quiet mode or Focus is on. {time}: a local time, such as 15:40.
/// {minutes}: whole minutes left, 1 or more.
pub const QUIET_UNTIL: TemplateKey<1> = TemplateKey::new("shell.quiet_until", ["time"]);
pub const QUIET_UNTIL_OFF: TextKey = TextKey::new("shell.quiet_until_off");
pub const QUIET_PRESENTING: TextKey = TextKey::new("shell.quiet_presenting");
pub const FOCUS_LEFT: TemplateKey<1> = TemplateKey::new("shell.focus_left", ["minutes"]);
/// The card's second line while either is on, and the Settings note.
pub const HONEST_LINE: TextKey = TextKey::new("shell.honest_line");
/// The element's menu: its rows, then the two levels they open, each with
/// its heading and a row back. {time}: a local time; {minutes}: 25, 50 or 90.
pub const QUIET_MENU: TextKey = TextKey::new("shell.quiet_menu");
pub const QUIET_TURN_OFF: TextKey = TextKey::new("shell.quiet_turn_off");
pub const FOCUS_MENU: TextKey = TextKey::new("shell.focus_menu");
pub const FOCUS_END: TextKey = TextKey::new("shell.focus_end");
pub const NOTIFICATION_SETTINGS: TextKey = TextKey::new("shell.notification_settings");
pub const QUIET_MODE: TextKey = TextKey::new("shell.quiet_mode");
pub const FOCUS: TextKey = TextKey::new("shell.focus");
/// Quiet mode's and Focus's tiles in quick settings, under their names.
pub const CALM_UNTIL: TemplateKey<1> = TemplateKey::new("shell.calm_until", ["time"]);
pub const CALM_UNTIL_OFF: TextKey = TextKey::new("shell.calm_until_off");
pub const CALM_PRESENTING: TextKey = TextKey::new("shell.calm_presenting");
pub const CALM_FOCUS_LEFT: TemplateKey<1> = TemplateKey::new("shell.calm_focus_left", ["minutes"]);
pub const QUIET_FOR_HALF_HOUR: TextKey = TextKey::new("shell.quiet_half_hour");
pub const QUIET_FOR_HOUR: TextKey = TextKey::new("shell.quiet_hour");
pub const QUIET_UNTIL_TOMORROW: TemplateKey<1> = TemplateKey::new("shell.quiet_tomorrow", ["time"]);
pub const QUIET_UNTIL_TURNED_OFF: TextKey = TextKey::new("shell.quiet_until_turned_off");
pub const FOCUS_FOR: TemplateKey<1> = TemplateKey::new("shell.focus_for", ["minutes"]);
pub const MENU_BACK: TextKey = TextKey::new("shell.back");
/// The run chip's line when Quiet mode or Focus ends. {names}: the apps that
/// asked for attention meanwhile, as a list.
pub const QUIET_ENDED: TextKey = TextKey::new("shell.quiet_ended");
pub const FOCUS_DONE: TemplateKey<1> = TemplateKey::new("shell.focus_done", ["minutes"]);
pub const WANTED_YOU: TemplateKey<1> = TemplateKey::new("shell.wanted_you", ["names"]);
/// The indicators' cards: by default, then with the apps named.
const IN_USE: [TextKey; 3] = [
    TextKey::new("shell.microphone_in_use"),
    TextKey::new("shell.camera_in_use"),
    TextKey::new("shell.location_in_use"),
];
const NAMED: [TemplateKey<1>; 3] = [
    TemplateKey::new("shell.microphone_named", ["app"]),
    TemplateKey::new("shell.camera_named", ["app"]),
    TemplateKey::new("shell.location_named", ["app"]),
];
pub const IN_USE_BY: PluralKey<0> = PluralKey::new("shell.in_use_by", []);
/// The language's card. {language}: its name in Windows' display language.
pub const INPUT_LANGUAGE: TemplateKey<1> = TemplateKey::new("shell.input_language", ["language"]);
/// Its second line. {layout}: the keyboard layout's name.
pub const KEYBOARD_LAYOUT: TemplateKey<1> = TemplateKey::new("shell.keyboard_layout", ["layout"]);

/// A local time as the bar writes one.
pub fn clock_time((hour, minute): (u8, u8)) -> String {
    format!("{hour:02}:{minute:02}")
}

/// What Quiet mode or Focus says on the element's card and its Wide row;
/// nothing while both are off.
pub fn quiet_words(quiet: QuietShown, catalog: &Catalog) -> Option<String> {
    match quiet {
        QuietShown::Off => None,
        QuietShown::Quiet { until: Some(time) } => Some(catalog.fill(QUIET_UNTIL, [&clock_time(time)])),
        QuietShown::Quiet { until: None } => Some(catalog.text(QUIET_UNTIL_OFF).to_owned()),
        QuietShown::Presenting => Some(catalog.text(QUIET_PRESENTING).to_owned()),
        QuietShown::Focus { minutes_left } => Some(catalog.fill(FOCUS_LEFT, [&minutes_left.to_string()])),
    }
}

/// The element's card: its state, and while it calms the bar, the line that
/// says Windows' own banners still show.
pub fn bell_lines(quiet: QuietShown, catalog: &Catalog) -> Vec<String> {
    match quiet_words(quiet, catalog) {
        Some(words) => vec![words, catalog.text(HONEST_LINE).to_owned()],
        None => vec![catalog.text(NOTIFICATIONS).to_owned()],
    }
}

fn device_index(kind: IndicatorKind) -> Option<usize> {
    match kind {
        IndicatorKind::Microphone => Some(0),
        IndicatorKind::Camera => Some(1),
        IndicatorKind::Location => Some(2),
        IndicatorKind::Language => None,
    }
}

/// The language's card: the language, and the keyboard layout when its name is
/// known.
fn language_lines(language: &LanguageShown, catalog: &Catalog) -> Vec<String> {
    let mut lines = vec![catalog.fill(INPUT_LANGUAGE, [language.name.as_str()])];
    if !language.layout.is_empty() {
        lines.push(catalog.fill(KEYBOARD_LAYOUT, [language.layout.as_str()]));
    }
    lines
}

/// An indicator's card: in use, and by how many apps; with the names asked
/// for, each app's own line.
pub fn indicator_lines(kind: IndicatorKind, shown: &IndicatorsShown, catalog: &Catalog) -> Vec<String> {
    let Some(index) = device_index(kind) else {
        return shown.language.iter().flat_map(|language| language_lines(language, catalog)).collect();
    };
    let Some(in_use) = shown.in_use(kind) else {
        return Vec::new();
    };
    if in_use.names.is_empty() {
        let mut lines = vec![catalog.text(IN_USE[index]).to_owned()];
        if in_use.apps > 1 {
            lines.push(catalog.count(IN_USE_BY, in_use.apps, []));
        }
        return lines;
    }
    in_use.names.iter().map(|name| catalog.fill(NAMED[index], [name.as_str()])).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{bell_lines, indicator_lines, quiet_words};
    use crate::locale::Catalog;
    use crate::ui::copy::ShownText;
    use crate::ui::status::{InUseShown, IndicatorKind, IndicatorsShown, LanguageShown, QuietShown};

    #[test]
    fn quiet_and_focus_say_until_when() {
        let english = Catalog::english();
        assert_eq!(quiet_words(QuietShown::Off, english), None);
        assert_eq!(quiet_words(QuietShown::Quiet { until: Some((9, 5)) }, english).as_deref(), Some("Quiet until 09:05"));
        assert_eq!(quiet_words(QuietShown::Quiet { until: None }, english).as_deref(), Some("Quiet until you turn it off"));
        assert_eq!(quiet_words(QuietShown::Focus { minutes_left: 18 }, english).as_deref(), Some("Focus: 18 min left"));
        assert_eq!(bell_lines(QuietShown::Off, english), ["Notifications"]);
        let quiet = bell_lines(QuietShown::Quiet { until: None }, english);
        assert_eq!(quiet.len(), 2);
        assert!(quiet[1].contains("Do not disturb"), "the honest line: {}", quiet[1]);
    }

    #[test]
    fn an_indicator_names_apps_only_when_names_were_asked_for() {
        let english = Catalog::english();
        let mut shown = IndicatorsShown {
            in_use: vec![InUseShown { kind: IndicatorKind::Microphone, apps: 2, names: Vec::new() }],
            language: None,
        };
        assert_eq!(indicator_lines(IndicatorKind::Microphone, &shown, english), ["Your microphone is in use", "In use by 2 apps"]);
        assert!(indicator_lines(IndicatorKind::Camera, &shown, english).is_empty());
        shown.in_use[0].names = vec![ShownText::clean("{app}"), ShownText::clean("Chat")];
        assert_eq!(
            indicator_lines(IndicatorKind::Microphone, &shown, english),
            ["{app} is using your microphone", "Chat is using your microphone"]
        );
    }

    #[test]
    fn the_language_says_its_name_and_its_letters() {
        let english = Catalog::english();
        let shown = IndicatorsShown {
            in_use: Vec::new(),
            language: Some(LanguageShown {
                letters: ShownText::clean("FRA"),
                name: ShownText::clean("French (France)"),
                layout: ShownText::clean("French (AZERTY)"),
                keyboard: None,
            }),
        };
        let lines = indicator_lines(IndicatorKind::Language, &shown, english);
        assert_eq!(lines, ["Input language: French (France)", "Keyboard layout: French (AZERTY)"]);
        let french = Catalog::bundled("fr").expect("bundled");
        let lines = indicator_lines(IndicatorKind::Language, &shown, french);
        assert_eq!(lines, ["Langue de saisie\u{A0}: French (France)", "Disposition du clavier\u{A0}: French (AZERTY)"]);
    }
}
