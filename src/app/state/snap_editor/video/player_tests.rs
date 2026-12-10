//! By hand: the player plays ten seconds of a real recording with its
//! sound, and says how late its frames came against the clock and how far
//! the clock drifted from the wall's time; then a pause holds, an exact
//! seek lands, and a release lets go. An exact seek made while it plays, to
//! the end of a removed span, goes on playing from there.

// -- Std Imports --
use std::path::PathBuf;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::player::{Player, PlayerCommand, PlayerFrame, PlayerState};
use crate::platform::{ComApartment, WorkerPoster};

const PLAY: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(2);

/// Poll `player` until `ready` says its state is, for `most` at most.
fn wait_for(player: &Player, most: Duration, ready: impl Fn(&PlayerState) -> bool) -> PlayerState {
    let begun = Instant::now();
    loop {
        let state = player.state();
        if ready(&state) || begun.elapsed() > most {
            return state;
        }
        std::thread::sleep(POLL);
    }
}

/// The next frame `player` puts out, for `most` at most.
fn next_frame(player: &Player, most: Duration) -> Option<PlayerFrame> {
    let begun = Instant::now();
    while begun.elapsed() < most {
        if let Some(frame) = player.take_frame() {
            return Some(frame);
        }
        std::thread::sleep(POLL);
    }
    None
}

/// By hand, under the lock the other test runs take:
/// `HEXWAY_TRIAL_CLIP_1080` names a recording with sound, then
/// `cargo test --release the_player_plays -- --ignored --nocapture`.
#[test]
#[ignore = "plays the recording named by HEXWAY_TRIAL_CLIP_1080 out loud for ten seconds; run by hand"]
fn the_player_plays_ten_seconds_in_time_with_its_sound() {
    let Some(path) = std::env::var_os("HEXWAY_TRIAL_CLIP_1080").map(PathBuf::from).filter(|path| path.is_file()) else {
        println!("player skipped=no-file variable=HEXWAY_TRIAL_CLIP_1080");
        return;
    };
    let _apartment = ComApartment::enter_multithreaded();
    let opened = Instant::now();
    let player = Player::start(path, (960, 540), WorkerPoster::nowhere()).expect("the player starts");
    let first = next_frame(&player, Duration::from_secs(10)).expect("the first frame");
    let state = wait_for(&player, Duration::from_secs(10), |state| state.facts.is_some() || state.failure.is_some());
    assert_eq!(state.failure, None, "the recording opens");
    let facts = state.facts.expect("its facts");
    println!("player open_ms={} first_ms={} facts={facts:?}", opened.elapsed().as_millis(), first.time_ms);
    assert_eq!((first.pixels.width(), first.pixels.height()), (960, 540));

    assert!(player.send(PlayerCommand::Play));
    let started = Instant::now();
    let first_played = next_frame(&player, Duration::from_secs(2)).expect("a frame once playing");
    let start_ms = started.elapsed().as_secs_f64() * 1000.0;
    // The clock against the wall, each read when a frame is taken: the
    // frame's stamp of the clock, and the time it was taken.
    let (anchor_wall, anchor_clock) = (Instant::now(), first_played.clock_ms);
    let (mut frames, mut late_total, mut late_most, mut last_time) = (1u32, 0f64, 0f64, first_played.time_ms);
    let (mut wall_ms, mut clock_ms) = (0f64, 0f64);
    while anchor_wall.elapsed() < PLAY {
        std::thread::sleep(POLL);
        let Some(frame) = player.take_frame() else { continue };
        (wall_ms, clock_ms) = (anchor_wall.elapsed().as_secs_f64() * 1000.0, frame.clock_ms - anchor_clock);
        let late = frame.clock_ms - frame.time_ms;
        (late_total, late_most) = (late_total + late, late_most.max(late));
        assert!(frame.time_ms > last_time, "frames go forward: {} after {last_time}", frame.time_ms);
        (frames, last_time) = (frames + 1, frame.time_ms);
    }
    let drift_ms = clock_ms - wall_ms;
    println!(
        "player start_ms={start_ms:.1} frames={frames} late_mean_ms={:.2} late_max_ms={late_most:.2} clock_ms={clock_ms:.1} \
         wall_ms={wall_ms:.1} drift_ms={drift_ms:.2} drift_per_minute_ms={:.2}",
        late_total / f64::from(frames),
        drift_ms * 60_000.0 / wall_ms
    );
    assert!(frames >= 270, "most of 300 frames shown: {frames}");
    assert!(late_most < 34.0, "no frame shown after its own time ended: {late_most}");

    assert!(player.send(PlayerCommand::Pause));
    let paused = wait_for(&player, Duration::from_secs(1), |state| !state.playing);
    let _ = player.take_frame();
    std::thread::sleep(Duration::from_millis(300));
    let held = player.state().position_ms - paused.position_ms;
    assert!(held.abs() < 1.0, "a pause holds: moved {held} ms");

    assert!(player.send(PlayerCommand::Seek { ms: 20_000, exact: true }));
    let sought = next_frame(&player, Duration::from_secs(2)).expect("the frame at 20 s");
    assert!(sought.time_ms <= 20_000.0 && 20_000.0 < sought.time_ms + 1000.0 / 30.0 + 0.5, "lands at {}", sought.time_ms);
    assert!(player.send(PlayerCommand::Mute(true)) && player.send(PlayerCommand::Play));
    let muted = next_frame(&player, Duration::from_secs(2)).expect("a frame, muted");
    assert!(player.state().muted && muted.time_ms >= sought.time_ms);

    assert!(player.send(PlayerCommand::Release));
    let released = wait_for(&player, Duration::from_secs(2), |state| state.released);
    assert!(released.released && !released.playing, "the file is let go");
    println!("player pause_held_ms={held:.2} seek_landed_ms={:.1} released=true", sought.time_ms);
}

/// By hand, as above: `cargo test --release the_player_plays_on_past -- --ignored --nocapture`.
#[test]
#[ignore = "plays the recording named by HEXWAY_TRIAL_CLIP_1080 out loud for two seconds; run by hand"]
fn the_player_plays_on_past_an_exact_seek_made_while_it_plays() {
    let Some(path) = std::env::var_os("HEXWAY_TRIAL_CLIP_1080").map(PathBuf::from).filter(|path| path.is_file()) else {
        println!("player skipped=no-file variable=HEXWAY_TRIAL_CLIP_1080");
        return;
    };
    let _apartment = ComApartment::enter_multithreaded();
    let player = Player::start(path, (960, 540), WorkerPoster::nowhere()).expect("the player starts");
    next_frame(&player, Duration::from_secs(10)).expect("the first frame");
    assert!(player.send(PlayerCommand::Seek { ms: 5_000, exact: true }) && player.send(PlayerCommand::Play));
    std::thread::sleep(Duration::from_millis(500));
    // A removed span's end, as the view sends it: tick 184, which starts at
    // 6 133.3, cut to the millisecond.
    let gap_end = 6_133.0;
    assert!(player.send(PlayerCommand::Seek { ms: 6_133, exact: true }));
    let begun = Instant::now();
    let (mut first, mut last, mut frames) = (None, None, 0u32);
    while begun.elapsed() < Duration::from_millis(1_500) {
        std::thread::sleep(POLL);
        let Some(frame) = player.take_frame().filter(|frame| frame.time_ms >= 6_000.0) else { continue };
        first.get_or_insert((frame.time_ms, frame.clock_ms));
        (last, frames) = (Some(frame.clock_ms), frames + 1);
    }
    let state = player.state();
    let (first, last) = (first.expect("a frame after the seek"), last.expect("a frame after the seek"));
    println!("player across first_time_ms={:.1} first_clock_ms={:.1} last_clock_ms={last:.1} frames={frames}", first.0, first.1);
    assert!(state.playing && state.failure.is_none(), "it still plays: {state:?}");
    assert!(first.1 >= gap_end, "the clock starts at the asked time: {}", first.1);
    assert!(first.0 >= gap_end, "no frame from before tick 184 shows: {}", first.0);
    assert!(last > gap_end + 1_000.0, "and goes on past it: {last}");
}
