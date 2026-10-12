//! The words of the Quick settings page, reached from the Bar page: the
//! volume's wheel and middle click, the volume per app, the media controls
//! on the bar with their titles, how long a paused player stays, and the
//! players kept off the bar; and the steps each change makes.

// -- Crate Imports --
use super::row_copy::{GROUP_RESET, RESET_PAGE_HELP, RowCopy, copy};
use crate::locale::{TemplateKey, TextKey};

pub const PAGE_QUICK_SETTINGS: TextKey = TextKey::new("settings.page.quick_settings");

const GROUP_QUICK_SETTINGS: TextKey = TextKey::new("settings.group.quick_settings");
const GROUP_QUICK_SETTINGS_BACK: TextKey = TextKey::new("settings.group.quick_settings_back");
const GROUP_SOUND: TextKey = TextKey::new("settings.group.sound");
const GROUP_MEDIA: TextKey = TextKey::new("settings.group.media");

pub const QUICK_SETTINGS_PAGE: RowCopy = copy(
    GROUP_QUICK_SETTINGS,
    TextKey::new("settings.row.quick_settings_page.label"),
    TextKey::new("settings.row.quick_settings_page.help"),
    TextKey::new("settings.row.quick_settings_page.keywords"),
);
pub const QUICK_SETTINGS_PAGE_BUTTON: TextKey = TextKey::new("settings.button.quick_settings_page");
pub const QUICK_SETTINGS_BACK: RowCopy = copy(
    GROUP_QUICK_SETTINGS_BACK,
    TextKey::new("settings.row.quick_settings_back.label"),
    TextKey::new("settings.row.quick_settings_back.help"),
    TextKey::new("settings.row.quick_settings_back.keywords"),
);
pub const VOLUME_WHEEL: RowCopy = copy(
    GROUP_SOUND,
    TextKey::new("settings.row.volume_wheel.label"),
    TextKey::new("settings.row.volume_wheel.help"),
    TextKey::new("settings.row.volume_wheel.keywords"),
)
.with_step(TextKey::new("settings.row.volume_wheel.step"));
pub const MIDDLE_CLICK: RowCopy = copy(
    GROUP_SOUND,
    TextKey::new("settings.row.middle_click.label"),
    TextKey::new("settings.row.middle_click.help"),
    TextKey::new("settings.row.middle_click.keywords"),
)
.with_step(TextKey::new("settings.row.middle_click.step"));
pub const VOLUME_PER_APP: RowCopy = copy(
    GROUP_SOUND,
    TextKey::new("settings.row.volume_per_app.label"),
    TextKey::new("settings.row.volume_per_app.help"),
    TextKey::new("settings.row.volume_per_app.keywords"),
)
.with_step(TextKey::new("settings.row.volume_per_app.step"));
pub const MEDIA_CONTROLS: RowCopy = copy(
    GROUP_MEDIA,
    TextKey::new("settings.row.media_controls.label"),
    TextKey::new("settings.row.media_controls.help"),
    TextKey::new("settings.row.media_controls.keywords"),
);
pub const MEDIA_TITLES: RowCopy = copy(
    GROUP_MEDIA,
    TextKey::new("settings.row.media_titles.label"),
    TextKey::new("settings.row.media_titles.help"),
    TextKey::new("settings.row.media_titles.keywords"),
)
.with_step(TextKey::new("settings.row.media_titles.step"));
pub const MEDIA_LINGER: RowCopy = copy(
    GROUP_MEDIA,
    TextKey::new("settings.row.media_linger.label"),
    TextKey::new("settings.row.media_linger.help"),
    TextKey::new("settings.row.media_linger.keywords"),
)
.with_step(TextKey::new("settings.row.media_linger.step"));
pub const LINGER_CHOICES: &[TextKey] = &[
    TextKey::new("settings.choice.media_linger.ten_minutes"),
    TextKey::new("settings.choice.media_linger.until_closed"),
    TextKey::new("settings.choice.media_linger.off"),
];
pub const HIDDEN_PLAYERS: RowCopy = copy(
    GROUP_MEDIA,
    TextKey::new("settings.row.hidden_players.label"),
    TextKey::new("settings.row.hidden_players.help"),
    TextKey::new("settings.row.hidden_players.keywords"),
);
pub const RESET_QUICK_SETTINGS: RowCopy = copy(
    GROUP_RESET,
    TextKey::new("settings.row.reset_quick_settings.label"),
    RESET_PAGE_HELP,
    TextKey::new("settings.row.reset_quick_settings.keywords"),
);

/// A hidden player's button, and the list with none.
pub const SHOW_PLAYER_AGAIN: TextKey = TextKey::new("settings.media.show_again");
pub const NO_HIDDEN_PLAYERS: TextKey = TextKey::new("settings.media.none_hidden");

/// The steps hiding a player and bringing it back make. {app}: its name.
pub const STEP_PLAYER_HIDDEN: TemplateKey<1> = TemplateKey::new("settings.step.player_hidden", ["app"]);
pub const STEP_PLAYER_SHOWN: TemplateKey<1> = TemplateKey::new("settings.step.player_shown", ["app"]);
