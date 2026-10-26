//! The `config.ini` line behind each lock. A key `config.ini` sets with a
//! valid value locks its row in the settings app, and the row names the very
//! line that sets it, as the person wrote it: its section, its key, its value
//! and its line number, never a reconstruction from the typed value. A
//! monitor section locks the bar keys it sets for its own screen alone.

// -- Crate Imports --
use super::config_file::ScreenSection;
use super::ini::IniDocument;
use super::look::{LookLayer, SettingKey};
use super::screens::BarKey;

/// One key `config.ini` locks, and the line that sets it: a singleton key,
/// or a bar key of a monitor section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LockLine<Key = SettingKey> {
    pub key: Key,
    /// The section's name, the key and the value, each as written.
    pub section: String,
    pub written_key: String,
    pub value: String,
    pub line_number: usize,
}

impl<Key> LockLine<Key> {
    /// The line as a row quotes it: `[look] thickness = 40`.
    pub fn text(&self) -> String {
        format!("[{}] {} = {}", self.section, self.written_key, self.value)
    }
}

/// The line behind every key `look` holds a valid value for, in key order.
pub(super) fn lock_lines(document: &IniDocument, look: &LookLayer) -> Vec<LockLine> {
    SettingKey::ALL
        .into_iter()
        .filter(|key| look.sets(*key))
        .filter_map(|key| {
            let section = document.section(key.section())?;
            let entry = key.winning_value(|name| section.entry(name), |entry| entry.value.as_str())?;
            Some(LockLine {
                key,
                section: section.name.clone(),
                written_key: entry.key.clone(),
                value: entry.value.clone(),
                line_number: entry.line_number,
            })
        })
        .collect()
}

/// The line behind every bar key a monitor section sets with a valid value,
/// in file order. Each line's section is the screen's device name as written;
/// the zone lists lock under their first line.
pub(super) fn screen_lock_lines(
    document: &IniDocument,
    screens: &[ScreenSection],
) -> Vec<LockLine<BarKey>> {
    screens
        .iter()
        .flat_map(|screen| {
            BarKey::ALL
                .into_iter()
                .filter(|key| screen.keys.sets(*key))
                .filter_map(|key| {
                    let section = document.section(&screen.device_name)?;
                    let entry = key
                        .names()
                        .iter()
                        .filter_map(|name| section.entry(name))
                        .min_by_key(|entry| entry.line_number)?;
                    Some(LockLine {
                        key,
                        section: section.name.clone(),
                        written_key: entry.key.clone(),
                        value: entry.value.clone(),
                        line_number: entry.line_number,
                    })
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::LockLine;
    use crate::config::look::SettingKey;
    use crate::config::reload_config_file;

    #[test]
    fn a_lock_names_the_line_as_written_and_an_invalid_value_locks_nothing() {
        let config = reload_config_file(Some(
            b"; mine\n[LOOK]\nThickness = 40\nform = blob\n[monitoring]\nsample_interval = 500\n",
        ))
        .expect("the file reads");
        let lines: Vec<(SettingKey, String, usize)> = config
            .locks
            .iter()
            .map(|lock: &LockLine| (lock.key, lock.text(), lock.line_number))
            .collect();
        assert_eq!(
            lines,
            [
                (SettingKey::Thickness, "[LOOK] Thickness = 40".to_owned(), 3),
                (
                    SettingKey::SampleInterval,
                    "[monitoring] sample_interval = 500".to_owned(),
                    6
                ),
            ]
        );
    }
}
