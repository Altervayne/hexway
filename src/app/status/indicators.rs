//! What Hexway's indicators show, from what the consent store and the input
//! language read: a device is in use while one of its entries has started
//! and not stopped, which is the record Windows' own icons follow; a key that
//! could not be read is Unknown and shows nothing. Apps are named only when
//! the person asked, from the entry's name (a package's family name or a
//! program's file), and the names stay on screen, never in a file or on the
//! error stream. The language shows only while two or more keyboard layouts
//! are installed.

// -- Crate Imports --
use crate::platform::{ConsentEntry, InputLanguage};
use crate::ui::copy::ShownText;
use crate::ui::{InUseShown, IndicatorKind, IndicatorsShown, LanguageShown};

/// The most apps named on one indicator's card.
const MOST_NAMED: usize = 3;

/// A device's use, as read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) enum DeviceUse {
    /// Not read yet, or its key could not be read.
    #[default]
    Unknown,
    Idle,
    /// In use by `apps` apps; named only when names were asked for.
    InUse { apps: usize, names: Vec<ShownText> },
}

/// The three devices' use, in `IndicatorKind` order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct IndicatorsState {
    pub(in crate::app) devices: [DeviceUse; 3],
}

/// An entry's app, as a person would name it: a package's family name
/// without its publisher, or a program's file without its extension.
fn app_name(entry: &str) -> ShownText {
    let file = entry.rsplit(['#', '\\']).next().unwrap_or(entry);
    let lower = file.to_ascii_lowercase();
    let name = if lower.ends_with(".exe") {
        &file[..file.len() - 4]
    } else {
        file.rsplit_once('_').map_or(file, |(family, _)| family)
    };
    ShownText::clean(name)
}

/// A device's use from its entries: `None` reads as Unknown.
pub(in crate::app) fn device_use(entries: Option<&[ConsentEntry]>, with_names: bool) -> DeviceUse {
    let Some(entries) = entries else {
        return DeviceUse::Unknown;
    };
    let using: Vec<&ConsentEntry> = entries.iter().filter(|entry| entry.last_start != 0 && entry.last_stop == 0).collect();
    if using.is_empty() {
        return DeviceUse::Idle;
    }
    let names = if with_names {
        using.iter().map(|entry| app_name(&entry.name)).filter(|name| !name.is_empty()).take(MOST_NAMED).collect()
    } else {
        Vec::new()
    };
    DeviceUse::InUse { apps: using.len(), names }
}

/// The language as the indicator shows it: only while two or more keyboard
/// layouts are installed, of one language or more.
pub(in crate::app) fn language_shown(reading: Option<&InputLanguage>) -> Option<LanguageShown> {
    let reading = reading.filter(|reading| reading.several)?;
    Some(LanguageShown {
        letters: ShownText::clean(&reading.letters),
        name: ShownText::clean(&reading.name),
        layout: ShownText::clean(&reading.layout),
        keyboard: reading.keyboard.as_deref().map(ShownText::clean),
    })
}

/// Every indicator that shows: the devices in use, then the language.
pub(in crate::app) fn indicators_shown(state: &IndicatorsState, language: Option<LanguageShown>) -> IndicatorsShown {
    let in_use = IndicatorKind::ALL
        .into_iter()
        .zip(&state.devices)
        .filter_map(|(kind, device)| match device {
            DeviceUse::InUse { apps, names } => Some(InUseShown { kind, apps: *apps, names: names.clone() }),
            DeviceUse::Unknown | DeviceUse::Idle => None,
        })
        .collect();
    IndicatorsShown { in_use, language }
}

/// The page of Windows' settings an indicator opens.
pub(in crate::app) fn privacy_page(kind: IndicatorKind) -> &'static str {
    match kind {
        IndicatorKind::Microphone => "ms-settings:privacy-microphone",
        IndicatorKind::Camera => "ms-settings:privacy-webcam",
        IndicatorKind::Location => "ms-settings:privacy-location",
        IndicatorKind::Language => "ms-settings:regionlanguage",
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DeviceUse, IndicatorsState, ShownText, app_name, device_use, indicators_shown, language_shown, privacy_page};
    use crate::platform::{ConsentEntry, InputLanguage};
    use crate::ui::{IndicatorKind, LanguageShown};

    fn entry(name: &str, last_start: u64, last_stop: u64) -> ConsentEntry {
        ConsentEntry { name: name.to_owned(), last_start, last_stop }
    }

    #[test]
    fn in_use_is_a_start_set_with_no_stop() {
        let entries = [
            entry("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe", 133_000, 0),
            entry("C:#Program Files#Chat#chat.exe", 133_000, 133_500),
            entry("C:#Tools#never.exe", 0, 0),
        ];
        assert_eq!(device_use(Some(&entries), false), DeviceUse::InUse { apps: 1, names: Vec::new() });
        let stopped = [entry("C:#Program Files#Chat#chat.exe", 133_000, 133_500), entry("x", 0, 0)];
        assert_eq!(device_use(Some(&stopped), true), DeviceUse::Idle);
        assert_eq!(device_use(Some(&[]), true), DeviceUse::Idle);
        assert_eq!(device_use(None, true), DeviceUse::Unknown, "a key not read shows nothing");
    }

    #[test]
    fn apps_are_named_only_when_asked_and_at_most_three() {
        let entries: Vec<ConsentEntry> =
            ["C:#A#one.exe", "C:#B#two.EXE", "Contoso.Chat_1a2b3c4d5e6f7", "C:#D#four.exe"].iter().map(|name| entry(name, 9, 0)).collect();
        let DeviceUse::InUse { apps, names } = device_use(Some(&entries), true) else {
            panic!("in use");
        };
        assert_eq!(apps, 4);
        let shown: Vec<&str> = names.iter().map(|name| name.as_str()).collect();
        assert_eq!(shown, ["one", "two", "Contoso.Chat"]);
        assert_eq!(app_name("C:#Odd#name.with.dots.exe").as_str(), "name.with.dots");
        assert_eq!(app_name("\u{202E}evil.exe").as_str(), "evil");
    }

    #[test]
    fn the_indicators_show_in_order_and_unknown_shows_nothing() {
        let state = IndicatorsState {
            devices: [
                DeviceUse::Unknown,
                DeviceUse::InUse { apps: 1, names: Vec::new() },
                DeviceUse::InUse { apps: 2, names: Vec::new() },
            ],
        };
        let letters = crate::ui::copy::ShownText::clean("FRA");
        let language = Some(LanguageShown { letters, name: Default::default(), layout: Default::default(), keyboard: None });
        let shown = indicators_shown(&state, language);
        assert_eq!(shown.kinds(), [IndicatorKind::Camera, IndicatorKind::Location, IndicatorKind::Language]);
        assert!(indicators_shown(&IndicatorsState::default(), None).kinds().is_empty());
    }

    #[test]
    fn the_language_shows_with_two_layouts_even_of_one_language() {
        let (letters, name, layout) = ("FRA".to_owned(), "French".to_owned(), "French".to_owned());
        let one = InputLanguage { letters, name, layout, keyboard: None, several: false };
        assert_eq!(language_shown(Some(&one)), None);
        let two = InputLanguage { several: true, keyboard: Some("US".to_owned()), ..one };
        let shown = language_shown(Some(&two)).expect("shown");
        let keyboard = shown.keyboard.as_ref().map(ShownText::as_str);
        assert_eq!((shown.letters.as_str(), keyboard, shown.layout.as_str()), ("FRA", Some("US"), "French"));
        assert_eq!(language_shown(None), None);
    }

    #[test]
    fn each_indicator_opens_its_own_settings_page() {
        let pages: Vec<&str> = IndicatorKind::ALL.into_iter().map(privacy_page).collect();
        assert_eq!(pages[0], "ms-settings:privacy-microphone");
        assert_eq!(pages[1], "ms-settings:privacy-webcam");
        assert_eq!(pages[2], "ms-settings:privacy-location");
        for (index, page) in pages.iter().enumerate() {
            assert!(page.starts_with("ms-settings:") && !pages[index + 1..].contains(page));
        }
    }
}
