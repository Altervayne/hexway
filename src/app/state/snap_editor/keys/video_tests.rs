//! The keys the tables list for the editor over a recording, fed to the
//! window's own routing: each one reaches the player or the cut's points as
//! the table says, and no key the table leaves out does.

// -- Crate Imports --
use super::editor_key;
use crate::config::EditorState;
use crate::platform::{Key, KeyEvent, KeyModifiers};
use crate::screen_tools::Document;
use crate::shortcuts::{Combo, KeyRef, SURFACE_KEYS, Scope, Surface};
use crate::ui::{EditorOutcome, EditorView, TransportPart, VideoAsk, VideoView};

/// Where the playhead stands: a step from it is one tick, a jump a second.
const PLAYHEAD: u64 = 5_000;

/// The events a press of `combo` makes: a letter or Space comes typed fresh,
/// the other keys as commands.
fn events_of(combo: &Combo) -> Vec<KeyEvent> {
    let modifiers = KeyModifiers { shift: combo.mods.shift, control: combo.mods.control, alt: combo.mods.alt };
    let pressed = |key| vec![KeyEvent::Pressed { key, modifiers, repeat: false }];
    match combo.key {
        KeyRef::Space => {
            let mut press = typed(' ');
            press.push(KeyEvent::Released { key: Key::Space });
            press
        }
        KeyRef::Letter(code) => typed(char::from(code).to_ascii_lowercase()),
        KeyRef::Left => pressed(Key::ArrowLeft),
        KeyRef::Right => pressed(Key::ArrowRight),
        KeyRef::Home => pressed(Key::Home),
        KeyRef::End => pressed(Key::End),
        other => panic!("no event for {other:?}: add how a press of it reads"),
    }
}

/// A character typed fresh: the announcement, then the character.
fn typed(character: char) -> Vec<KeyEvent> {
    let announced = KeyEvent::Pressed { key: Key::Typing, modifiers: KeyModifiers::default(), repeat: false };
    vec![announced, KeyEvent::Character(character)]
}

/// The ids of the table's keys that `events` answers over a recording 10 s
/// long, its playhead at `PLAYHEAD`.
fn answered(events: &[KeyEvent]) -> Vec<&'static str> {
    let mut view = EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true));
    let document = Document::new_video(1920, 1080, 10_000).expect("a video");
    view.set_playback((PLAYHEAD, false, false), None);
    let mut outcome = EditorOutcome::Nothing;
    for key in events.iter().filter_map(editor_key) {
        let effect = view.key(key, &document);
        if effect.outcome != EditorOutcome::Nothing {
            outcome = effect.outcome;
        }
    }
    let mut ids = Vec::new();
    match outcome {
        EditorOutcome::Transport(TransportPart::PlayPause) => ids.push("video.play"),
        EditorOutcome::Transport(TransportPart::Cut) => ids.push("video.cut"),
        EditorOutcome::Transport(TransportPart::Mute) => ids.push("video.mute"),
        _ => {}
    }
    for ask in view.take_video_asks() {
        if let VideoAsk::Seek { ms, exact: true } = ask {
            ids.push(match (ms, ms.abs_diff(PLAYHEAD)) {
                (0, _) => "video.to_start",
                (9_999, _) => "video.to_end",
                (_, 1_000) => "video.jump",
                (_, 33 | 34) => "video.step",
                _ => "an unexpected seek",
            });
        }
    }
    match view.cut_points() {
        Some((Some(PLAYHEAD), None)) => ids.push("video.mark_in"),
        Some((None, Some(PLAYHEAD))) => ids.push("video.mark_out"),
        _ => {}
    }
    ids
}

/// Each key of the video editor's table with the events that press it.
fn listed() -> Vec<(&'static str, Vec<KeyEvent>)> {
    let video = SURFACE_KEYS.iter().filter(|def| def.scope == Scope::Surface(Surface::Video));
    video.flat_map(|def| def.keys.iter().map(move |combo| (def.id, events_of(combo)))).collect()
}

#[test]
fn every_key_the_table_lists_for_the_video_editor_does_what_the_table_says() {
    let table = listed();
    assert_eq!(table.len(), 11, "play, step x2, jump x2, start, end, in, out, cut, mute");
    for (id, events) in &table {
        assert_eq!(answered(events), [*id], "{id}: {events:?}");
    }
}

#[test]
fn no_key_the_table_leaves_out_reaches_the_player() {
    let table = listed();
    let held = [
        KeyModifiers::default(),
        KeyModifiers { shift: true, ..KeyModifiers::default() },
        KeyModifiers { control: true, ..KeyModifiers::default() },
        KeyModifiers { shift: true, control: true, alt: false },
        KeyModifiers { alt: true, ..KeyModifiers::default() },
    ];
    let keys = [Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown, Key::Home, Key::End, Key::Tab, Key::Enter, Key::Delete, Key::Backspace, Key::Escape];
    let mut candidates: Vec<Vec<KeyEvent>> = vec![typed(' ')];
    candidates.extend(('a'..='z').map(typed));
    for key in keys {
        candidates.extend(held.iter().map(|modifiers| vec![KeyEvent::Pressed { key, modifiers: *modifiers, repeat: false }]));
    }
    for events in candidates {
        let ids = answered(&events);
        assert!(ids.len() <= 1, "{events:?} answers {ids:?}");
        if let Some(id) = ids.first() {
            assert!(table.contains(&(*id, events.clone())), "{events:?} answers {id}, which the table does not give it");
        }
    }
}

#[test]
fn a_held_key_s_repeat_answers_nothing_but_the_arrows_which_step_on() {
    for (id, events) in listed() {
        let Some(KeyEvent::Character(character)) = events.last().copied() else {
            continue;
        };
        assert_eq!(answered(&[KeyEvent::Character(character)]), Vec::<&str>::new(), "{id}: a repeat comes without the fresh announcement");
    }
    let held = |key| KeyEvent::Pressed { key, modifiers: KeyModifiers::default(), repeat: true };
    assert_eq!(answered(&[held(Key::ArrowRight)]), ["video.step"]);
    assert_eq!(answered(&[held(Key::Home)]), Vec::<&str>::new(), "a held Home goes once");
}
