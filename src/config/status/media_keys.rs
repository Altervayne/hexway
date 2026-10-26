//! `[media]`: whether the bar's media controls show the title, how long a
//! paused player stays on the bar, the players kept off the bar, by app id,
//! and where the controls sit on a left-aligned and on a centered top or
//! bottom bar (`place_centered`, read under its older `place_centred` too). A hidden player's id is an identity the person chose to keep,
//! never what was playing: nothing here ever holds a title, an artist or art.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::{LayerSource, SettingKey, parse_token, token_of};
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_MEDIA: &str = "media";
pub(in crate::config) const KEY_TITLES: &str = "titles";
pub(in crate::config) const KEY_LINGER: &str = "linger";
pub(in crate::config) const KEY_HIDDEN_APPS: &str = "hidden_apps";
pub(in crate::config) const KEY_PLACE: &str = "place";
pub(in crate::config) const KEY_PLACE_CENTERED: &str = "place_centered";
/// The name earlier builds wrote `place_centered` under, read still.
pub(in crate::config) const OLDER_KEY_PLACE_CENTRED: &str = "place_centred";

const MEDIA_KEYS: &[&str] =
    &[KEY_TITLES, KEY_LINGER, KEY_HIDDEN_APPS, KEY_PLACE, KEY_PLACE_CENTERED, OLDER_KEY_PLACE_CENTRED];

/// How many hidden players are read; the rest stay in the file unused.
pub const MOST_HIDDEN_PLAYERS: usize = 64;

/// How long a paused player stays on the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaLinger {
    #[default]
    TenMinutes,
    /// Until the player closes its session.
    UntilClosed,
    /// It leaves as soon as it pauses.
    Off,
}

impl MediaLinger {
    const TOKENS: [(MediaLinger, &'static str); 3] = [
        (MediaLinger::TenMinutes, "ten_minutes"),
        (MediaLinger::UntilClosed, "until_closed"),
        (MediaLinger::Off, "off"),
    ];

    fn parse(raw_value: &str) -> Result<MediaLinger, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "ten_minutes, until_closed or off")
    }

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }
}

/// Where the media controls sit on a left-aligned top or bottom bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaPlace {
    /// Centred, sliding toward the bar's end as the windows need room.
    Middle,
    /// Beside the first module of the bar's end.
    #[default]
    BarEnd,
}

impl MediaPlace {
    const TOKENS: [(MediaPlace, &'static str); 2] = [(MediaPlace::Middle, "middle"), (MediaPlace::BarEnd, "end")];

    fn parse(raw_value: &str) -> Result<MediaPlace, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "middle or end")
    }

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }
}

/// Where the media controls sit on a centred top or bottom bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CentredMediaPlace {
    /// At the bar's start, the side a centred bar leaves free.
    #[default]
    Left,
    BarEnd,
}

impl CentredMediaPlace {
    const TOKENS: [(CentredMediaPlace, &'static str); 2] =
        [(CentredMediaPlace::Left, "left"), (CentredMediaPlace::BarEnd, "end")];

    pub(in crate::config) fn parse(raw_value: &str) -> Result<CentredMediaPlace, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "left or end")
    }

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }
}

/// What one file says about media. An absent or invalid key leaves its
/// field `None`, and the resolver takes the next layer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaLayer {
    pub titles: Option<bool>,
    pub linger: Option<MediaLinger>,
    /// The players kept off the bar, as written.
    pub hidden_apps: Option<Vec<String>>,
    pub place: Option<MediaPlace>,
    pub place_centred: Option<CentredMediaPlace>,
}

/// What media runs on: `config.ini` over `settings.ini` over the defaults,
/// key by key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveMedia {
    pub titles: bool,
    pub linger: MediaLinger,
    /// The players kept off the bar, by app id; at most 64.
    pub hidden_apps: Vec<String>,
    pub place: MediaPlace,
    pub place_centred: CentredMediaPlace,
}

impl Default for EffectiveMedia {
    fn default() -> Self {
        EffectiveMedia {
            titles: true,
            linger: MediaLinger::TenMinutes,
            hidden_apps: Vec::new(),
            place: MediaPlace::BarEnd,
            place_centred: CentredMediaPlace::Left,
        }
    }
}

impl EffectiveMedia {
    pub(in crate::config) fn layered(config: &MediaLayer, settings: &MediaLayer) -> EffectiveMedia {
        let default = EffectiveMedia::default();
        EffectiveMedia {
            titles: config.titles.or(settings.titles).unwrap_or(default.titles),
            linger: config.linger.or(settings.linger).unwrap_or(default.linger),
            hidden_apps: config
                .hidden_apps
                .clone()
                .or_else(|| settings.hidden_apps.clone())
                .map(|apps| apps.into_iter().take(MOST_HIDDEN_PLAYERS).collect())
                .unwrap_or_default(),
            place: config.place.or(settings.place).unwrap_or(default.place),
            place_centred: config.place_centred.or(settings.place_centred).unwrap_or(default.place_centred),
        }
    }

    /// Whether the player `app_id` is kept off the bar.
    pub fn hides(&self, app_id: &str) -> bool {
        self.hidden_apps.iter().any(|hidden| hidden.eq_ignore_ascii_case(app_id))
    }
}

/// A hidden players list as written: comma separated, `none` for empty, each
/// id once, ignoring case.
fn parse_hidden(raw_value: &str) -> Result<Vec<String>, &'static str> {
    let mut apps: Vec<String> = Vec::new();
    for app in raw_value.split(',').map(str::trim) {
        if app.is_empty() || app.eq_ignore_ascii_case("none") {
            continue;
        }
        if !apps.iter().any(|kept| kept.eq_ignore_ascii_case(app)) {
            apps.push(app.to_owned());
        }
    }
    Ok(apps)
}

/// A hidden players list as Hexway writes it.
pub fn hidden_apps_text(apps: &[String]) -> String {
    if apps.is_empty() { "none".to_owned() } else { apps.join(", ") }
}

/// Read the `[media]` section into a layer, reporting unknown keys and
/// invalid values.
pub(in crate::config) fn read_media_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut MediaLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, MEDIA_KEYS, diagnostics);
    let fallback = |default: &str| match source {
        LayerSource::ConfigFile => format!("settings.ini or {default}"),
        LayerSource::SettingsFile => default.to_owned(),
    };
    layer.titles = read_value(section, KEY_TITLES, parse_bool, fallback("on"), diagnostics).map(|(on, _)| on);
    layer.linger = read_value(section, KEY_LINGER, MediaLinger::parse, fallback("ten_minutes"), diagnostics)
        .map(|(linger, _)| linger);
    layer.hidden_apps =
        read_value(section, KEY_HIDDEN_APPS, parse_hidden, fallback("none"), diagnostics).map(|(apps, _)| apps);
    layer.place = read_value(section, KEY_PLACE, MediaPlace::parse, fallback("end"), diagnostics).map(|(place, _)| place);
    // The older name wins when both are written.
    layer.place_centred = SettingKey::MediaPlaceCentred.read_names().find_map(|name| {
        read_value(section, name, CentredMediaPlace::parse, fallback("left"), diagnostics).map(|(place, _)| place)
    });
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EffectiveMedia, MOST_HIDDEN_PLAYERS, MediaLayer, MediaLinger, hidden_apps_text};
    use crate::config::store_from_text;

    #[test]
    fn the_keys_read_and_a_hidden_list_keeps_each_player_once() {
        let store = store_from_text(
            "[media]\ntitles = off\nlinger = until_closed\nhidden_apps = Spotify.exe, chrome, SPOTIFY.EXE,, none\n",
        );
        let layer = store.look().media.clone();
        assert_eq!(layer.titles, Some(false));
        assert_eq!(layer.linger, Some(MediaLinger::UntilClosed));
        assert_eq!(layer.hidden_apps.as_deref(), Some(&["Spotify.exe".to_owned(), "chrome".to_owned()][..]));
        let effective = EffectiveMedia::layered(&MediaLayer::default(), &layer);
        assert!(effective.hides("spotify.exe") && effective.hides("Chrome") && !effective.hides("vlc"));
        assert_eq!(hidden_apps_text(&effective.hidden_apps), "Spotify.exe, chrome");
        assert_eq!(hidden_apps_text(&[]), "none");
        let bad = store_from_text("[media]\nlinger = forever\n");
        assert_eq!(bad.look().media.linger, None);
        assert_eq!(EffectiveMedia::layered(&MediaLayer::default(), &bad.look().media).linger, MediaLinger::TenMinutes);
    }

    #[test]
    fn the_places_default_to_the_bar_s_end_and_the_left_and_read_both_keys() {
        use super::{CentredMediaPlace, MediaPlace};
        let effective = EffectiveMedia::layered(&MediaLayer::default(), &MediaLayer::default());
        assert_eq!((effective.place, effective.place_centred), (MediaPlace::BarEnd, CentredMediaPlace::Left));
        let layer = store_from_text("[media]\nplace = Middle\nplace_centered = end\n").look().media.clone();
        assert_eq!((layer.place, layer.place_centred), (Some(MediaPlace::Middle), Some(CentredMediaPlace::BarEnd)));
        let bad = store_from_text("[media]\nplace = left\nplace_centered = middle\n").look().media.clone();
        assert_eq!((bad.place, bad.place_centred), (None, None), "each key reads its own choices only");
        assert_eq!((MediaPlace::BarEnd.token(), CentredMediaPlace::Left.token()), ("end", "left"));
    }

    #[test]
    fn at_most_sixty_four_hidden_players_are_used() {
        let many: Vec<String> = (0..100).map(|index| format!("app{index}")).collect();
        let layer = MediaLayer {
            hidden_apps: Some(many),
            ..MediaLayer::default()
        };
        let effective = EffectiveMedia::layered(&MediaLayer::default(), &layer);
        assert_eq!(effective.hidden_apps.len(), MOST_HIDDEN_PLAYERS);
        assert!(!effective.hides("app64"));
    }
}
