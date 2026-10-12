//! `[media]`: whether the bar's media controls show the title, how long a
//! paused player stays on the bar, and the players kept off the bar, by app
//! id. A hidden player's id is an identity the person chose to keep, never
//! what was playing: nothing here ever holds a title, an artist or art.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::{LayerSource, parse_token, token_of};
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_MEDIA: &str = "media";
pub(in crate::config) const KEY_TITLES: &str = "titles";
pub(in crate::config) const KEY_LINGER: &str = "linger";
pub(in crate::config) const KEY_HIDDEN_APPS: &str = "hidden_apps";

const MEDIA_KEYS: &[&str] = &[KEY_TITLES, KEY_LINGER, KEY_HIDDEN_APPS];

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

/// What one file says about media. An absent or invalid key leaves its
/// field `None`, and the resolver takes the next layer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaLayer {
    pub titles: Option<bool>,
    pub linger: Option<MediaLinger>,
    /// The players kept off the bar, as written.
    pub hidden_apps: Option<Vec<String>>,
}

/// What media runs on: `config.ini` over `settings.ini` over the defaults,
/// key by key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectiveMedia {
    pub titles: bool,
    pub linger: MediaLinger,
    /// The players kept off the bar, by app id; at most 64.
    pub hidden_apps: Vec<String>,
}

impl Default for EffectiveMedia {
    fn default() -> Self {
        EffectiveMedia {
            titles: true,
            linger: MediaLinger::TenMinutes,
            hidden_apps: Vec::new(),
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
