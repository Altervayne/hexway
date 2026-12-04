//! What an editor window asks of its player. The view queues asks as the
//! person uses the dock, the keys and the timeline; once the window has
//! handled the event they are carried to the player here, in order, as its
//! commands. A window that loses the front pauses its player: a recording
//! does not play on behind the window being worked in.

// -- Crate Imports --
use super::super::super::AppState;
use super::super::EditorInstance;
use super::editing::VideoEditing;
use super::player::PlayerCommand;
use crate::platform::WindowHandle;
use crate::ui::VideoAsk;

/// The player's command for what the view asked.
pub(super) fn command_of(ask: VideoAsk) -> PlayerCommand {
    match ask {
        VideoAsk::Play => PlayerCommand::Play,
        VideoAsk::Pause => PlayerCommand::Pause,
        VideoAsk::Seek { ms, exact } => PlayerCommand::Seek { ms, exact },
        VideoAsk::Mute(muted) => PlayerCommand::Mute(muted),
    }
}

/// Whether a window that is `in_front` or not leaves its recording playing
/// when it `plays`: it does only while in front.
pub(super) fn leaves_playing(in_front: bool, plays: bool) -> bool {
    !in_front && plays
}

impl VideoEditing {
    /// Hand the player `asks`, in order. Whether it took every one: not when
    /// the window has no player, or the player has stopped.
    pub(in crate::app::state) fn carry(&self, asks: &[VideoAsk]) -> bool {
        self.player.as_ref().is_some_and(|player| asks.iter().all(|ask| player.send(command_of(*ask))))
    }

    /// Pause the player when it plays and the window is not in front.
    fn pause_behind(&self, in_front: bool) {
        let Some(player) = self.player.as_ref() else {
            return;
        };
        if leaves_playing(in_front, player.state().playing) {
            player.send(PlayerCommand::Pause);
        }
    }
}

impl EditorInstance {
    /// The window gave up the front: its recording stops playing.
    pub(in crate::app::state) fn pause_if_behind(&self) {
        if let Some(video) = self.video.as_ref() {
            video.pause_behind(self.handle.is_foreground());
        }
    }
}

impl AppState {
    /// Carry to the player of the editor `window` what its view asked since
    /// the last event.
    pub(in crate::app::state) fn carry_video_asks(&mut self, window: WindowHandle) {
        let Some(editor) = self.snap_editors.find_mut(window) else {
            return;
        };
        let asks = editor.view.take_video_asks();
        if asks.is_empty() {
            return;
        }
        let carried = editor.video.as_ref().is_some_and(|video| video.carry(&asks));
        if !carried {
            eprintln!("hexway: a recording's player took no command ({asks:?}): it has stopped or is not there");
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{command_of, leaves_playing};
    use crate::app::state::snap_editor::video::player::PlayerCommand;
    use crate::ui::VideoAsk;

    #[test]
    fn each_ask_of_the_view_is_the_player_s_command_of_the_same_name() {
        assert_eq!(command_of(VideoAsk::Play), PlayerCommand::Play);
        assert_eq!(command_of(VideoAsk::Pause), PlayerCommand::Pause);
        assert_eq!(command_of(VideoAsk::Seek { ms: 1_033, exact: true }), PlayerCommand::Seek { ms: 1_033, exact: true });
        assert_eq!(command_of(VideoAsk::Seek { ms: 9, exact: false }), PlayerCommand::Seek { ms: 9, exact: false });
        assert_eq!(command_of(VideoAsk::Mute(true)), PlayerCommand::Mute(true));
    }

    #[test]
    fn a_window_out_of_front_pauses_a_recording_that_plays_and_leaves_the_rest() {
        assert!(leaves_playing(false, true), "the window was deactivated while it played");
        assert!(!leaves_playing(true, true), "in front, it plays on");
        assert!(!leaves_playing(false, false), "paused already: nothing to send");
    }
}
