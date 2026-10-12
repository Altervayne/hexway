//! What the UI asks of the sound and media workers. Every sound command
//! carries a target, never a step, so the worker can serve only the newest
//! of each kind: a fast drag on the slider sends hundreds of levels and the
//! output hears a handful. Media commands are kept in order, since two
//! presses of play and pause mean what they say; only seeks to one session
//! give way to the newest.

// -- Crate Imports --
use crate::platform::MediaAction;

/// A change asked of the sound worker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum SoundCommand {
    /// The output's level, from 0 to 100.
    SetLevel(u8),
    SetMuted(bool),
    /// A mixer session's level and mute, by its key.
    SetSessionLevel(u64, u8),
    SetSessionMuted(u64, bool),
    /// Read the per-app sessions while the mixer is open, or stop.
    Mixer(bool),
}

impl SoundCommand {
    /// What the command sets: two commands of one slot, the newest wins.
    fn slot(self) -> (u8, u64) {
        match self {
            SoundCommand::SetLevel(_) => (0, 0),
            SoundCommand::SetMuted(_) => (1, 0),
            SoundCommand::SetSessionLevel(key, _) => (2, key),
            SoundCommand::SetSessionMuted(key, _) => (3, key),
            SoundCommand::Mixer(_) => (4, 0),
        }
    }
}

/// A command asked of the media worker, for one session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct MediaCommand {
    pub(in crate::app) token: u64,
    pub(in crate::app) action: MediaAction,
}

/// `commands`, oldest first, with each slot's newest kept, in the order of
/// those newest.
pub(in crate::app) fn coalesce_sound(commands: &[SoundCommand]) -> Vec<SoundCommand> {
    let mut kept: Vec<SoundCommand> = Vec::new();
    for command in commands.iter().rev() {
        if !kept.iter().any(|newer| newer.slot() == command.slot()) {
            kept.push(*command);
        }
    }
    kept.reverse();
    kept
}

/// `commands`, oldest first, with a seek dropped when a newer seek to the
/// same session follows it.
pub(in crate::app) fn coalesce_media(commands: &[MediaCommand]) -> Vec<MediaCommand> {
    let seek_later = |index: usize, token: u64| {
        commands[index + 1..]
            .iter()
            .any(|later| later.token == token && matches!(later.action, MediaAction::Seek(_)))
    };
    commands
        .iter()
        .enumerate()
        .filter(|(index, command)| !matches!(command.action, MediaAction::Seek(_)) || !seek_later(*index, command.token))
        .map(|(_, command)| *command)
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MediaCommand, SoundCommand, coalesce_media, coalesce_sound};
    use crate::platform::MediaAction;

    #[test]
    fn the_newest_level_wins_and_each_kind_keeps_its_own() {
        use SoundCommand::{Mixer, SetLevel, SetMuted, SetSessionLevel, SetSessionMuted};
        let dragged: Vec<SoundCommand> = (0..200).map(|level| SetLevel((level % 101) as u8)).collect();
        assert_eq!(coalesce_sound(&dragged), [SetLevel(98)]);
        let mixed = [
            SetLevel(10),
            SetMuted(true),
            SetSessionLevel(7, 20),
            SetLevel(30),
            SetSessionLevel(8, 40),
            SetSessionLevel(7, 50),
            SetMuted(false),
            Mixer(true),
            SetSessionMuted(7, true),
            Mixer(false),
        ];
        assert_eq!(
            coalesce_sound(&mixed),
            [SetLevel(30), SetSessionLevel(8, 40), SetSessionLevel(7, 50), SetMuted(false), SetSessionMuted(7, true), Mixer(false)]
        );
        assert!(coalesce_sound(&[]).is_empty());
    }

    #[test]
    fn media_commands_keep_their_order_and_only_seeks_give_way() {
        let command = |token, action| MediaCommand { token, action };
        let sent = [
            command(1, MediaAction::TogglePlayPause),
            command(1, MediaAction::Seek(10)),
            command(2, MediaAction::Seek(5)),
            command(1, MediaAction::TogglePlayPause),
            command(1, MediaAction::Seek(20)),
            command(1, MediaAction::Next),
        ];
        assert_eq!(
            coalesce_media(&sent),
            [
                command(1, MediaAction::TogglePlayPause),
                command(2, MediaAction::Seek(5)),
                command(1, MediaAction::TogglePlayPause),
                command(1, MediaAction::Seek(20)),
                command(1, MediaAction::Next),
            ]
        );
    }
}
