//! Whether Hexway's windows may show glass, followed live while glass is
//! asked for. What Windows says of effects comes from its own thread; the
//! contrast theme, energy saver and the session are read here, each at once.
//! Together they are one state, and a change of it draws every open window
//! again and tells an open Settings window. Glass that is lost is a change
//! too, and is tried again (`retry`). While glass is not asked for, nothing
//! runs and nothing is read.

// Submodules.
mod bar_steps;
mod bars;
mod news;
mod retry;

// -- Std Imports --
use std::io;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::timers::surface_timers::GLASS_TIMER;
use crate::platform::{
    EffectsReading, EffectsWatch, FrameBeat, SystemEvent, WindowHandle, contrast_theme, energy_saver_on, read_session_place,
};
use crate::render::{GlassFacts, GlassSignal, GlassState, GlassStudio, SolidReason};
use news::{GlassNews, glass_news};
use retry::{GlassRetry, RetryStep};

/// How long the compositor stays once no window may have glass: what it held
/// is off the windows by then, and glass wanted back soon still has it.
const LET_GO_WAIT: Duration = Duration::from_secs(1);

/// The longest turning glass off waits for its threads, about a frame. One
/// still held by Windows then ends by itself: it only holds its own objects
/// and posts to a window that no longer listens for it.
const LEAVE_LIMIT: Duration = Duration::from_millis(16);

/// The glass of the application's windows. Field order is drop order; every
/// window's surface goes before it.
#[derive(Default)]
pub(super) struct GlassSide {
    /// Glass, or solid and why; `None` while glass is not asked for.
    pub(super) state: Option<GlassState>,
    wanted: bool,
    /// `None` while glass is asked for too when its threads did not start.
    following: Option<Following>,
    /// The signals as last read, a loss of the glass left out.
    read: Option<GlassFacts>,
    retry: GlassRetry,
    /// What every window's glass shares. It holds nothing until a window has
    /// some.
    pub(super) studio: GlassStudio,
}

/// The two threads glass needs, both parked at rest.
struct Following {
    effects: EffectsWatch,
    /// The frames its motions are stepped by.
    frames: FrameBeat,
}

impl Following {
    fn start(host: WindowHandle) -> io::Result<Following> {
        Ok(Following { effects: EffectsWatch::start(host)?, frames: FrameBeat::start(host.worker_poster())? })
    }

    /// Tell both threads to stop, without waiting.
    fn signal_stop(&self) {
        self.effects.signal_stop();
        self.frames.signal_stop();
    }

    fn finish_by(&mut self, deadline: Instant) {
        self.effects.finish_by(deadline);
        self.frames.finish_by(deadline);
    }
}

impl GlassSide {
    /// Have `FrameComposed` come with each composed frame until `end`, and
    /// once after it.
    pub(super) fn beat_until(&self, end: Instant) {
        if let Some(following) = &self.following {
            following.frames.beat_until(end);
        }
    }

    /// Tell both threads to stop, without waiting.
    pub(super) fn signal_stop(&self) {
        if let Some(following) = &self.following {
            following.signal_stop();
        }
    }

    /// Wait for them until `deadline`.
    pub(super) fn finish_by(&mut self, deadline: Instant) {
        if let Some(following) = &mut self.following {
            following.finish_by(deadline);
        }
    }

    /// Ask for glass, or no longer. Returns whether that is new.
    fn want(&mut self, wanted: bool, start: impl FnOnce() -> io::Result<Following>) -> bool {
        if wanted == self.wanted {
            return false;
        }
        self.wanted = wanted;
        self.begin_again();
        if wanted {
            self.follow_signals(start);
        } else {
            self.signal_stop();
            self.finish_by(Instant::now() + LEAVE_LIMIT);
            self.following = None;
        }
        true
    }

    fn follow_signals(&mut self, start: impl FnOnce() -> io::Result<Following>) {
        if self.following.is_none() {
            match start() {
                Ok(following) => self.following = Some(following),
                Err(error) => eprintln!("hexway: glass cannot be followed, windows stay solid: {error}"),
            }
        }
    }

    /// Something changed that may have been in the way of what failed or was
    /// refused: all of it has every try again.
    fn begin_again(&mut self) {
        self.retry.begin_again();
        self.studio.forget_refusals();
    }

    /// The state now.
    fn work_out(&mut self, software_renderer: bool) -> Option<GlassState> {
        if !self.wanted {
            return None;
        }
        let Some(following) = &self.following else {
            return Some(GlassState::Solid(SolidReason::Failed));
        };
        let read = glass_facts(following.effects.latest(), software_renderer);
        Some(self.state_of(read))
    }

    /// The state `read` gives, and every try back when it is not what was
    /// read last: only a real change gives them back.
    fn state_of(&mut self, read: GlassFacts) -> GlassState {
        if self.read.replace(read) != Some(read) {
            self.begin_again();
        }
        GlassState::of(&GlassFacts { failed: self.studio.has_failed(), ..read })
    }

    /// Whether the timer has something to look at again in `state`.
    fn is_due(&self, state: Option<GlassState>) -> bool {
        is_tried_again(state) || (state == Some(GlassState::Glass) && self.studio.is_waiting())
    }
}

/// Whether the studio may hold a compositor in `state`.
fn may_hold(state: Option<GlassState>) -> bool {
    matches!(state, Some(GlassState::Glass | GlassState::Solid(SolidReason::Failed)))
}

/// Whether `state` may pass by itself with nothing to say so. What the
/// effects' thread could not read, it asks for again itself.
fn is_tried_again(state: Option<GlassState>) -> bool {
    matches!(
        state,
        Some(GlassState::Solid(
            SolidReason::Failed | SolidReason::Unread(GlassSignal::ContrastTheme | GlassSignal::EnergySaver)
        ))
    )
}

/// The facts glass depends on, `effects` as their thread last read them,
/// before any loss of the glass itself.
fn glass_facts(effects: EffectsReading, software_renderer: bool) -> GlassFacts {
    GlassFacts {
        contrast_theme: contrast_theme(),
        transparency: effects.transparency,
        energy_saver: energy_saver_on(),
        remote_session: Some(read_session_place().remote),
        software_renderer,
        effects_supported: effects.supported,
        effects_fast: effects.fast,
        failed: false,
    }
}

impl AppState {
    /// Ask for glass while the look is glass and there are bars to show it.
    pub(super) fn follow_glass_look(&mut self) {
        self.want_glass(!self.role.is_module() && self.settings.effective.look.glass.is_on());
    }

    /// Ask for glass, or no longer. Asked for, the signals are followed, and
    /// the state is solid until all have been read; no longer, both threads
    /// stop and every window's glass goes.
    fn want_glass(&mut self, wanted: bool) {
        let host = self.host.handle();
        if self.glass.want(wanted, || Following::start(host)) {
            let poster = host.worker_poster();
            self.glass.studio.on_news(move || drop(poster.post_signal(SystemEvent::GlassSignalsChanged)));
            self.follow_glass();
        }
    }

    /// Work out whether glass may show now, and show what changed: every
    /// open window draws again, and one that stands as it should is the same.
    pub(super) fn follow_glass(&mut self) {
        let state = self.glass.work_out(self.render_device.uses_software_renderer());
        let before = std::mem::replace(&mut self.glass.state, state);
        match self.glass.retry.after(self.glass.is_due(state), Instant::now()) {
            RetryStep::Keep => {}
            RetryStep::Wait(wait) => self.start_glass_timer(wait),
            RetryStep::Stop => self.host.handle().stop_timer(GLASS_TIMER),
        }
        let changed = self.glass.studio.take_changed();
        if before == state && !changed {
            return;
        }
        self.cover_lost_bars();
        if before != state && before == Some(GlassState::Glass) {
            // Windows that do not draw now lose theirs too.
            self.glass.studio.clear();
        }
        if may_hold(before) && !may_hold(state) && !is_tried_again(state) {
            self.start_glass_timer(LET_GO_WAIT);
        }
        if before != state {
            self.refresh_settings_window();
        }
        // A lost render device draws everything again once it is replaced.
        if !self.render_device_lost {
            self.repaint_every_window();
        }
    }

    fn start_glass_timer(&self, wait: Duration) {
        if let Err(error) = self.host.handle().start_interval_timer(GLASS_TIMER, wait) {
            eprintln!("hexway: the next look at glass could not be scheduled: {error}");
        }
    }

    /// The glass timer's tick: try lost or refused glass again, or let the
    /// compositor go when no window may have any.
    pub(super) fn on_glass_timer(&mut self) {
        self.host.handle().stop_timer(GLASS_TIMER);
        self.glass.retry.ticked();
        let host = self.host.handle();
        match self.glass.state {
            Some(GlassState::Glass) if !self.glass.studio.is_waiting() => {}
            Some(GlassState::Glass) => drop(self.glass.studio.try_again()),
            Some(GlassState::Solid(SolidReason::Failed)) => {
                self.glass.follow_signals(|| Following::start(host));
                self.glass.studio.try_again();
            }
            _ => self.glass.studio.let_go(),
        }
        self.follow_glass();
    }

    /// The render device was rebuilt: what kept glass away may have gone with
    /// the old one.
    pub(super) fn retry_glass(&mut self) {
        if self.glass.wanted {
            self.glass.begin_again();
            self.follow_glass();
        }
    }

    /// A system event, as it matters to glass.
    pub(super) fn hear_glass(&mut self, event: SystemEvent) {
        if !self.glass.wanted {
            return;
        }
        let news = glass_news(event);
        if let Some(following) = &self.glass.following {
            match news {
                GlassNews::Signals | GlassNews::Anew => following.effects.read_again(news == GlassNews::Anew),
                GlassNews::Frame => following.frames.heard(),
                GlassNews::Effects | GlassNews::Nothing => {}
            }
        }
        match news {
            GlassNews::Anew => self.retry_glass(),
            GlassNews::Signals | GlassNews::Effects => self.follow_glass(),
            GlassNews::Frame => self.step_bars(),
            GlassNews::Nothing => {}
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Following, GlassSide, RetryStep, glass_facts, is_tried_again};
    use crate::platform::{EffectsReading, WindowHandle};
    use crate::render::{GlassFacts, GlassSignal, GlassState, SolidReason};
    use std::io;
    use std::time::{Duration, Instant};

    const FAILED: Option<GlassState> = Some(GlassState::Solid(SolidReason::Failed));

    fn starts() -> io::Result<Following> {
        Following::start(WindowHandle::for_test(0))
    }

    #[test]
    fn until_glass_is_asked_for_there_is_no_state_no_thread_and_no_compositor() {
        let mut side = GlassSide::default();
        assert!(side.work_out(false).is_none() && side.following.is_none() && !side.studio.has_failed());
        let source = include_str!("mod.rs");
        let hear = &source[source.find("pub(super) fn hear_glass(").expect("the function")..];
        let first = hear.find("if !self.glass.wanted {").expect("the way out");
        assert!(first < hear.find("glass_news(event)").expect("the rest"), "an event costs one look");
    }

    #[test]
    fn glass_is_asked_for_once_and_let_go_without_holding_its_caller() {
        let mut side = GlassSide::default();
        assert!(!side.want(false, starts), "nothing to turn off");
        assert!(side.want(true, starts) && side.following.is_some());
        assert_ne!(side.work_out(false), Some(GlassState::Glass), "solid until every signal is read");
        assert!(!side.want(true, || unreachable!("it runs already")));
        let begun = Instant::now();
        assert!(side.want(false, starts) && side.following.is_none());
        assert!(begun.elapsed() < Duration::from_millis(300), "{:?}", begun.elapsed());
        assert!(side.work_out(false).is_none());
    }

    #[test]
    fn threads_that_did_not_start_leave_windows_solid_and_glass_can_still_be_turned_off_and_on() {
        let refuses = || Err(io::Error::other("no thread"));
        let mut side = GlassSide::default();
        assert!(side.want(true, refuses));
        assert_eq!(side.work_out(false), FAILED);
        assert!(is_tried_again(FAILED));
        assert!(side.want(false, refuses), "turned off all the same");
        assert!(side.work_out(false).is_none());
        assert!(side.want(true, refuses));
        side.follow_signals(starts);
        assert!(side.following.is_some(), "a later try starts them");
    }

    #[test]
    fn a_loss_and_what_is_read_here_are_tried_again_and_no_setting_of_the_person_s_is() {
        for reason in [
            SolidReason::Failed,
            SolidReason::Unread(GlassSignal::ContrastTheme),
            SolidReason::Unread(GlassSignal::EnergySaver),
        ] {
            assert!(is_tried_again(Some(GlassState::Solid(reason))), "{reason:?}");
        }
        for reason in [
            SolidReason::ContrastTheme,
            SolidReason::TransparencyOff,
            SolidReason::EnergySaver,
            SolidReason::RemoteSession,
            SolidReason::EffectsSlow,
            SolidReason::Unread(GlassSignal::EffectsFast),
        ] {
            assert!(!is_tried_again(Some(GlassState::Solid(reason))), "{reason:?}");
        }
        assert!(!is_tried_again(Some(GlassState::Glass)) && !is_tried_again(None));
    }

    #[test]
    fn a_change_draws_every_kind_of_window_again_and_another_compositor_starts_only_from_the_timer() {
        let source = include_str!("mod.rs");
        let (code, _) = source.split_once("// # Tests #").expect("the tests start after the code");
        let follow = &code[code.find("fn follow_glass(").expect("the function")..];
        assert!(follow.contains("self.repaint_every_window();"));
        assert_eq!(code.matches(".try_again()").count(), 2);
        let timer = &code[code.find("fn on_glass_timer(").expect("the function")..];
        assert_eq!(timer.matches(".try_again()").count(), 2);
        assert!(!include_str!("../render_recovery.rs").contains("try_again"));
    }

    #[test]
    fn a_lasting_failure_under_a_stream_of_unchanged_signals_is_tried_three_times_and_left() {
        let mut side = GlassSide::default();
        let read = glass_facts(EffectsReading::default(), false);
        side.state_of(read);
        let mut now = Instant::now();
        let mut waits = Vec::new();
        // An event a second for an hour, and the timer as it was asked for.
        let mut due_at = None;
        for _ in 0..3600 {
            if due_at.is_some_and(|due: Instant| due <= now) {
                due_at = None;
                side.retry.ticked();
            }
            side.state_of(read);
            if let RetryStep::Wait(wait) = side.retry.after(true, now) {
                waits.push(wait.as_secs());
                due_at = Some(now + wait);
            }
            now += Duration::from_secs(1);
        }
        assert_eq!(waits, [1, 5, 30]);
        side.state_of(GlassFacts { transparency: Some(true), ..read });
        assert_eq!(side.retry.after(true, now), RetryStep::Wait(Duration::from_secs(1)), "a reading changed");
    }

    #[test]
    fn effects_not_read_yet_are_never_glass() {
        let facts = glass_facts(EffectsReading::default(), false);
        assert_ne!(GlassState::of(&facts), GlassState::Glass);
        let plain = GlassFacts {
            contrast_theme: Some(false),
            energy_saver: Some(false),
            remote_session: Some(false),
            ..facts
        };
        assert_eq!(GlassState::of(&plain), GlassState::Solid(SolidReason::Unread(GlassSignal::Transparency)));
    }
}
