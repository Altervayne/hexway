//! The words of the sound and the media: the cluster's Wide row, the volume
//! popup, the quick settings panel's sound rows, the media panel, and the
//! menus of the cluster and the media controls. Names that come from Windows
//! or a player (a device, a title, an app) are values, never words here.

// -- Crate Imports --
use crate::locale::{TemplateKey, TextKey};

/// A Wide bar's volume row while muted, after the device's name.
pub const VOLUME_MUTED_WORD: TextKey = TextKey::new("status.muted");
/// There is no output device: the Wide row and the panel's output row.
pub const VOLUME_NO_OUTPUT: TextKey = TextKey::new("status.no_output");
/// The volume popup when there is no output device.
pub const CHIP_NO_OUTPUT: TextKey = TextKey::new("status.chip_no_output");
/// The output row's second line.
pub const OPENS_SOUND: TextKey = TextKey::new("status.opens_sound");
/// The output row when Windows gives the device no name.
pub const OUTPUT_UNNAMED: TextKey = TextKey::new("status.output_unnamed");
/// The mixer's row for Windows' own sounds.
pub const SYSTEM_SOUNDS: TextKey = TextKey::new("status.system_sounds");
/// A mixer row Windows refused a change for.
pub const RUNS_AS_ADMINISTRATOR: TextKey = TextKey::new("status.runs_as_administrator");
/// The cluster's menu.
pub const SOUND_SETTINGS: TextKey = TextKey::new("status.sound_settings");
pub const VOLUME_MIXER: TextKey = TextKey::new("status.volume_mixer");

/// A session's state, in the media panel's other players.
pub const MEDIA_PLAYING: TextKey = TextKey::new("media.playing");
pub const MEDIA_PAUSED: TextKey = TextKey::new("media.paused");
/// A session with no length: a live stream.
pub const MEDIA_LIVE: TextKey = TextKey::new("media.live");
pub const NOTHING_PLAYING: TextKey = TextKey::new("media.nothing_playing");
/// Over the other sessions in the media panel.
pub const OTHER_PLAYERS: TextKey = TextKey::new("media.other_players");
/// A player with no name to show.
pub const UNNAMED_PLAYER: TextKey = TextKey::new("media.unnamed_player");
/// The media controls' menu. {app}: the player's name.
pub const GO_TO_PLAYER: TemplateKey<1> = TemplateKey::new("media.go_to", ["app"]);
pub const HIDE_PLAYER: TemplateKey<1> = TemplateKey::new("media.hide_on_bar", ["app"]);
/// Under the menu's Hide row when the most players are hidden already.
pub const HIDDEN_FULL: TextKey = TextKey::new("media.hidden_full");

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GO_TO_PLAYER, HIDE_PLAYER};
    use crate::locale::{Catalog, offered_languages};

    #[test]
    fn a_name_that_reads_like_a_placeholder_is_written_as_it_is() {
        for tag in offered_languages() {
            let catalog = Catalog::bundled(tag).expect("bundled");
            for name in ["{app}", "{title}", "{{app}}", "%s"] {
                for key in [GO_TO_PLAYER, HIDE_PLAYER] {
                    let text = catalog.fill(key, [name]);
                    assert_eq!(text.matches(name).count(), 1, "{tag} {text:?}");
                    let around = catalog.fill(key, [""]);
                    assert_eq!(text.chars().count(), around.chars().count() + name.chars().count(), "{tag} {text:?}");
                }
            }
        }
    }
}
