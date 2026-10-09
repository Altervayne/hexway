//! What `config.ini` locks, as the effective settings answer it: a key it
//! sets for every screen, the line behind it, and the bar keys a monitor
//! section sets for its own screen alone.

// -- Crate Imports --
use super::EffectiveSettings;
use crate::config::lock_lines::LockLine;
use crate::config::look::SettingKey;

impl EffectiveSettings {
    /// Whether `config.ini` holds a valid value for a look key, so a value set
    /// in the app for it would never show.
    pub fn is_locked(&self, key: SettingKey) -> bool {
        self.locked_keys.contains(&key)
    }

    /// The `config.ini` line that locks `key`, if one does.
    pub fn lock(&self, key: SettingKey) -> Option<&LockLine> {
        self.locks.iter().find(|lock| lock.key == key)
    }

    /// Every lock, in key order.
    pub fn locks(&self) -> &[LockLine] {
        &self.locks
    }

    /// Whether a value set in the app for `key` would never show on the
    /// screen named `device_name`: `config.ini` sets it for every screen, or
    /// that screen's own monitor section sets it.
    pub fn is_locked_on_screen(&self, key: SettingKey, device_name: &str) -> bool {
        self.is_locked(key) || self.screen_lock(key, device_name).is_some()
    }

    /// The monitor section line that locks `key` on `device_name`'s screen.
    pub fn screen_lock(&self, key: SettingKey, device_name: &str) -> Option<&LockLine> {
        self.screen_locks
            .iter()
            .find(|lock| lock.key == key && lock.section.eq_ignore_ascii_case(device_name))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::look::{LookLayer, SettingKey};
    use crate::config::{ScreenFacts, reload_config_file, resolve};

    const FIRST: &str = r"\\.\DISPLAY1";
    const SECOND: &str = r"\\.\DISPLAY2";

    #[test]
    fn a_monitor_section_locks_its_bar_keys_on_its_own_screen_with_its_line() {
        let config = reload_config_file(Some(
            b"[look]\nbar_style = console\n[\\\\.\\display1]\nform = islands\nwidth = blob\n",
        ))
        .expect("the file reads");
        let screens = [FIRST, SECOND].map(|device_name| ScreenFacts {
            device_name,
            is_main: device_name == FIRST,
            is_primary: device_name == FIRST,
        });
        let settings = resolve(&LookLayer::default(), &config, &screens, |_, _, _| Ok(())).settings;
        assert!(!settings.is_locked(SettingKey::Form));
        assert!(settings.is_locked_on_screen(SettingKey::Form, FIRST));
        assert!(!settings.is_locked_on_screen(SettingKey::Form, SECOND));
        assert!(
            !settings.is_locked_on_screen(SettingKey::Width, FIRST),
            "an invalid value locks nothing"
        );
        assert!(settings.is_locked_on_screen(SettingKey::BarStyle, SECOND));
        let line = settings
            .screen_lock(SettingKey::Form, FIRST)
            .expect("its line");
        assert_eq!(
            (line.text(), line.line_number),
            (r"[\\.\display1] form = islands".to_owned(), 4)
        );
    }
}
