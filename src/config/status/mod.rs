//! The status side's singleton sections, read the same way from both files,
//! and the calendar paths as the reader takes them. Each section is its own
//! file.

// Submodules.
mod calendar_keys;
mod calendar_paths;
mod media_keys;
mod personality_keys;
#[cfg(test)]
mod place_centered_tests;
mod quiet_keys;
mod sound_keys;
mod status_icons;
mod world_clock_keys;

pub use calendar_keys::{CALENDAR_FILE_SLOTS, CalendarLayer};
pub(in crate::config) use calendar_keys::{
    KEY_AGENDA, KEY_NEXT_EVENT, SECTION_CALENDAR, calendar_file_key, read_calendar_section,
};
pub use calendar_paths::{CalendarPath, calendar_file_name, calendar_paths, hexway_folders};
pub use media_keys::{
    CentredMediaPlace, EffectiveMedia, MOST_HIDDEN_PLAYERS, MediaLayer, MediaLinger, MediaPlace, hidden_apps_text,
};
pub(in crate::config) use media_keys::{
    KEY_HIDDEN_APPS, KEY_LINGER, KEY_PLACE, KEY_PLACE_CENTERED, KEY_TITLES, OLDER_KEY_PLACE_CENTRED, SECTION_MEDIA,
    read_media_section,
};
pub use personality_keys::{EffectivePersonality, PersonalityLayer};
pub(in crate::config) use personality_keys::{
    KEY_CALM_ON_SAVER, KEY_LIVING_MARK, KEY_STARTUP_REVEAL, SECTION_PERSONALITY, read_personality_section,
};
pub use quiet_keys::{EffectiveQuiet, QuietLayer};
pub(in crate::config) use quiet_keys::{KEY_PRESENTING, KEY_QUIET_HOTKEY, SECTION_QUIET, read_quiet_section};
pub use sound_keys::{EffectiveQuickSettings, QuickSettingsLayer};
pub(in crate::config) use sound_keys::{
    KEY_BLUETOOTH_GUARD, KEY_ICONS, KEY_INDICATOR_APPS, KEY_MIDDLE_CLICK, KEY_MIXER, KEY_NETWORK_NAME, KEY_WHEEL,
    SECTION_QUICK_SETTINGS, read_quick_settings_section,
};
pub use status_icons::{StatusIcon, StatusIcons};
pub use world_clock_keys::{WORLD_CLOCK_SLOTS, WorldClock, WorldClockLayer};
pub(in crate::config) use world_clock_keys::{
    WORLD_CLOCK_KEYS, read_world_clocks, world_label_key, world_zone_key,
};
