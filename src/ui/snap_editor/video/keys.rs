//! The keys of the player over a recording, which come before the editor's
//! own: Space plays and pauses, Left and Right step one tick of the grid and
//! Shift with them a second, Home and End go to the first frame and the last,
//! I and O set the cut's points at the playhead, X cuts between them and M
//! mutes. A letter or Space acts once per press: a held key's repeats come
//! without the fresh-character signal and do nothing. Any other key is left
//! to the editor. The keys act through the transport, so a button and its key
//! are one thing.

// -- Crate Imports --
use super::transport::{ahead, behind, first_kept, jumped, last_kept, stepped};
use super::transport_draw::TransportPart;
use crate::screen_tools::Document;
use crate::ui::snap_editor::EditorOutcome;
use crate::ui::snap_editor::keys::{EditorKey, KeyEffect};
use crate::ui::snap_editor::EditorView;

impl EditorView {
    /// A pan began: Space, if held, was for the pan and will not play.
    pub(in crate::ui::snap_editor) fn space_panned(&mut self) {
        if let Some(video) = self.video.as_mut().filter(|video| video.space.is_some()) {
            video.space = Some(true);
        }
    }

    /// `key` over a recording: its effect when the player answers it, none
    /// for a still, a window that cannot edit, or a key that is not the
    /// player's.
    pub(in crate::ui::snap_editor) fn video_key(&mut self, key: EditorKey, document: &Document) -> Option<KeyEffect> {
        let kept = document.kept()?;
        let duration = kept.duration_ms();
        let video = self.video.as_mut().filter(|video| !video.cannot_edit)?;
        let playhead = video.playhead_ms;
        if key == EditorKey::Typing {
            video.fresh = true;
            return Some(KeyEffect::default());
        }
        let fresh = matches!(key, EditorKey::Space | EditorKey::Letter(_)) && std::mem::take(&mut video.fresh);
        let mut effect = KeyEffect::default();
        match key {
            EditorKey::Space if fresh => video.space = Some(false),
            EditorKey::Space => {}
            EditorKey::SpaceUp => {
                if video.space.take() == Some(false) {
                    effect.outcome = EditorOutcome::Transport(TransportPart::PlayPause);
                }
            }
            EditorKey::Home => effect.redraw = self.seek_to(first_kept(kept), true),
            EditorKey::End => effect.redraw = self.seek_to(last_kept(kept), true),
            EditorKey::Nudge { across, down: 0, big, .. } if across != 0 => {
                let forward = across > 0;
                let to = if big { jumped(playhead, forward, duration) } else { stepped(playhead, if forward { 1 } else { -1 }, duration) };
                let to = if forward { ahead(kept, to) } else { behind(kept, to) }.unwrap_or(playhead);
                if !big {
                    self.pause_for_edit();
                }
                effect.redraw = self.seek_to(to, true);
            }
            EditorKey::Letter(letter) => match letter.to_ascii_uppercase() {
                'I' | 'O' if fresh => effect.redraw = self.set_point(letter.eq_ignore_ascii_case(&'O'), duration),
                'X' if fresh => effect.outcome = EditorOutcome::Transport(TransportPart::Cut),
                'M' if fresh => effect.outcome = EditorOutcome::Transport(TransportPart::Mute),
                'I' | 'O' | 'X' | 'M' => {}
                _ => return None,
            },
            _ => return None,
        }
        Some(effect)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::transport::VideoAsk;
    use super::super::{TransportPart, VideoView};
    use crate::config::{EditorState, EditorTool};
    use crate::screen_tools::{Document, MarkKind, Pixel, StillRect, TimeSpan};
    use crate::ui::snap_editor::{EditorKey, EditorOutcome, EditorView};

    fn video() -> (EditorView, Document) {
        let view = EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true));
        (view, Document::new_video(1920, 1080, 10_000).expect("a video"))
    }

    /// A character typed fresh: the signal, then the key.
    fn typed(view: &mut EditorView, document: &Document, key: EditorKey) -> crate::ui::snap_editor::keys::KeyEffect {
        view.key(EditorKey::Typing, document);
        view.key(key, document)
    }

    fn nudge(across: i8, big: bool) -> EditorKey {
        EditorKey::Nudge { across, down: 0, big, held: false }
    }

    #[test]
    fn space_and_the_letters_act_once_per_press_and_a_held_key_repeats_nothing() {
        let (mut view, document) = video();
        assert_eq!(typed(&mut view, &document, EditorKey::Space).outcome, EditorOutcome::Nothing, "a press waits for the release");
        assert_eq!(view.key(EditorKey::Space, &document).outcome, EditorOutcome::Nothing, "the repeat of a held Space");
        assert_eq!(view.key(EditorKey::SpaceUp, &document).outcome, EditorOutcome::Transport(TransportPart::PlayPause));
        assert_eq!(view.key(EditorKey::SpaceUp, &document).outcome, EditorOutcome::Nothing, "a release with no press");
        assert_eq!(typed(&mut view, &document, EditorKey::Letter('x')).outcome, EditorOutcome::Transport(TransportPart::Cut));
        assert_eq!(typed(&mut view, &document, EditorKey::Letter('M')).outcome, EditorOutcome::Transport(TransportPart::Mute));
        assert_eq!(view.key(EditorKey::Letter('m'), &document).outcome, EditorOutcome::Nothing, "a held M");
    }

    #[test]
    fn space_held_while_a_drag_pans_does_not_play_on_release() {
        let (mut view, document) = video();
        typed(&mut view, &document, EditorKey::Space);
        view.space_panned();
        assert_eq!(view.key(EditorKey::SpaceUp, &document).outcome, EditorOutcome::Nothing, "the pan had it");
        typed(&mut view, &document, EditorKey::Space);
        assert_eq!(view.key(EditorKey::SpaceUp, &document).outcome, EditorOutcome::Transport(TransportPart::PlayPause), "the next press is a plain one");
        view.space_panned();
        assert_eq!(view.key(EditorKey::SpaceUp, &document).outcome, EditorOutcome::Nothing, "a pan with no Space held changes nothing");
    }

    #[test]
    fn i_and_o_set_the_points_and_the_letters_of_the_rail_do_not_arm_a_tool_over_a_recording() {
        let (mut view, document) = video();
        view.set_playback((2_000, false, false), None);
        assert!(typed(&mut view, &document, EditorKey::Letter('i')).redraw);
        view.set_playback((3_000, false, false), None);
        assert!(typed(&mut view, &document, EditorKey::Letter('O')).redraw);
        assert_eq!(view.video.as_ref().map(|video| (video.cut_in, video.cut_out)), Some((Some(2_000), Some(3_000))));
        assert_eq!(view.tool, EditorTool::Select, "O is Ellipse's and X is Hide's on a still");
        typed(&mut view, &document, EditorKey::Letter('t'));
        assert_eq!(view.tool, EditorTool::Text, "a letter that is not the player's still arms its tool");
    }

    #[test]
    fn the_arrows_step_a_tick_and_with_shift_a_second_and_home_and_end_go_to_the_ends() {
        let (mut view, document) = video();
        view.set_playback((5_000, false, false), None);
        view.key(nudge(1, false), &document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 5_033, exact: true }]);
        view.key(nudge(-1, true), &document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 4_033, exact: true }], "a second back from 5 033 lands on a tick");
        view.key(EditorKey::Home, &document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 0, exact: true }]);
        view.key(EditorKey::End, &document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 9_999, exact: true }]);
    }

    #[test]
    fn an_arrow_across_steps_even_with_a_mark_selected_and_up_and_down_still_nudge_it() {
        let (mut view, mut document) = video();
        let bounds = StillRect { left: 10.0, top: 10.0, right: 80.0, bottom: 30.0 };
        let kind = MarkKind::Text { bounds, text: "hi".to_owned(), plate: true, wrap: None };
        let id = document.add_with_span(kind, Pixel { red: 1, green: 2, blue: 3 }, 16.0, TimeSpan::new(0, 10_000, 10_000)).expect("a mark");
        view.select_only(id);
        view.set_playback((5_000, false, false), None);
        let down = view.key(EditorKey::Nudge { across: 0, down: 1, big: false, held: false }, &document);
        assert!(down.edit.is_some() && view.take_video_asks().is_empty(), "down nudges the mark and does not step");
        let across = view.key(nudge(1, false), &document);
        assert!(across.edit.is_none() && across.redraw, "across steps and does not nudge");
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 5_033, exact: true }]);
    }

    #[test]
    fn a_step_while_playing_pauses_first_and_a_jump_keeps_playing() {
        let (mut view, document) = video();
        view.set_playback((5_000, true, false), None);
        view.key(nudge(1, false), &document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Pause, VideoAsk::Seek { ms: 5_033, exact: true }]);
        view.set_playback((5_033, true, false), None);
        view.key(nudge(1, true), &document);
        assert_eq!(view.take_video_asks(), [VideoAsk::Seek { ms: 6_033, exact: true }]);
    }

    #[test]
    fn over_a_still_none_of_these_keys_is_the_player_s() {
        let mut still = EditorView::restored(&EditorState::default(), (400, 300), 96, true);
        let document = Document::new(400, 300).expect("a document");
        for key in [EditorKey::Space, EditorKey::SpaceUp, EditorKey::Home, EditorKey::End, EditorKey::Typing, nudge(1, false)] {
            assert_eq!(still.key(key, &document).outcome, EditorOutcome::Nothing);
        }
        assert!(typed(&mut still, &document, EditorKey::Letter('o')).redraw);
        assert_eq!(still.tool, EditorTool::Ellipse, "O is still the Ellipse's");
    }
}
