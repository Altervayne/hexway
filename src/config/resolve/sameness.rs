//! Whether two resolved settings come to the same thing, as the handover
//! asks before it renames `config.ini`. Every field is named here, so a field
//! added to the settings has to be weighed before this compiles.

// -- Crate Imports --
use super::EffectiveSettings;

impl EffectiveSettings {
    /// Whether `other` resolves to what these settings do, the launchers and
    /// the locks `config.ini` holds aside: those are the file's, not what
    /// shows.
    pub fn same_as(&self, other: &EffectiveSettings) -> bool {
        let EffectiveSettings {
            look,
            bars,
            screen_bars,
            new_screens,
            launcher: _,
            monitoring,
            start_hotkey,
            hotkey_screen,
            start_lock_layout,
            start_side,
            start_side_items,
            start_terminal,
            window_list,
            hives,
            dock,
            ring,
            calendar_files,
            calendar_next_event,
            calendar_agenda,
            world_clocks,
            quick_settings,
            media,
            personality,
            quiet,
            tray,
            history,
            keys,
            updates,
            account,
            motion,
            language,
            locked_keys: _,
            locks: _,
            screen_locks: _,
        } = self;
        *look == other.look
            && *bars == other.bars
            && *screen_bars == other.screen_bars
            && *new_screens == other.new_screens
            && *monitoring == other.monitoring
            && *start_hotkey == other.start_hotkey
            && *hotkey_screen == other.hotkey_screen
            && *start_lock_layout == other.start_lock_layout
            && *start_side == other.start_side
            && *start_side_items == other.start_side_items
            && *start_terminal == other.start_terminal
            && *window_list == other.window_list
            && *hives == other.hives
            && *dock == other.dock
            && *ring == other.ring
            && *calendar_files == other.calendar_files
            && *calendar_next_event == other.calendar_next_event
            && *calendar_agenda == other.calendar_agenda
            && *world_clocks == other.world_clocks
            && *quick_settings == other.quick_settings
            && *media == other.media
            && *personality == other.personality
            && *quiet == other.quiet
            && *tray == other.tray
            && *history == other.history
            && *keys == other.keys
            && *updates == other.updates
            && *account == other.account
            && *motion == other.motion
            && *language == other.language
    }
}
