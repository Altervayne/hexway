//! Which sound sources a recording can take, read off the UI thread: whether
//! a microphone is the default capture device and whether Windows' privacy
//! switches keep apps from it. The look goes to a worker of its own as the
//! app starts, as Hexsnap is asked for and as Settings opens, so an audio
//! service that does not answer holds up only that worker. The UI thread
//! reads the last answer and never waits; before the first, the microphone
//! is not offered and nothing is said of why. An answer that changes the
//! offer reaches the pre-record bar on show and Settings when open. One
//! look waits at a time: an ask while one is out adds none behind it.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

// -- Crate Imports --
use super::super::super::AppState;
use super::super::active_tool::ActiveTool;
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::platform::{ConsentCapability, SystemEvent, consent_denied, microphone_present};
use crate::screen_tools::{MicrophoneAccess, SoundOffer};

const WORKER_NAME: &str = "sound-offer";

/// The sources a recording can take now, by the enumerator and the privacy
/// switches, never an open stream: opening one would show the microphone in
/// use. Called on the worker alone.
fn read_sound_offer() -> SoundOffer {
    let microphone = MicrophoneAccess::of(microphone_present(), consent_denied(ConsentCapability::Microphone));
    SoundOffer { microphone, system_sound: true }
}

/// The worker looking, and the last answer.
pub(in crate::app::state::screen_tool) struct SoundOffers {
    worker: Option<RequestWorker<()>>,
    outcomes: OutcomeQueue<SoundOffer>,
    known: Option<SoundOffer>,
    /// A look is out and not answered.
    asked: bool,
}

impl Default for SoundOffers {
    fn default() -> SoundOffers {
        SoundOffers { worker: None, outcomes: outcome_queue(), known: None, asked: false }
    }
}

impl SoundOffers {
    /// What the UI shows: the last answer, else the offer before a look.
    pub(super) fn offer(&self) -> SoundOffer {
        self.known.unwrap_or(SoundOffer::UNREAD)
    }

    /// Ask for a look with `read`, the worker started on the first ask and
    /// waking the UI thread with `notify`; none while one is out.
    fn ask_with(&mut self, notify: impl Fn() + Send + 'static, read: impl Fn() -> SoundOffer + Send + 'static) {
        if self.asked {
            return;
        }
        if self.worker.is_none() {
            let serve = move |(): (), _: &AtomicBool| read();
            match RequestWorker::spawn_multithreaded(WORKER_NAME, ServeOrder::InOrder, Arc::clone(&self.outcomes), notify, serve) {
                Ok(worker) => self.worker = Some(worker),
                Err(error) => return eprintln!("hexway: {error}; the microphone is not offered"),
            }
        }
        self.asked = self.worker.as_ref().is_some_and(|worker| worker.request(()));
    }

    /// Ask the worker to stop, without waiting.
    pub(super) fn signal_stop(&self) {
        if let Some(worker) = &self.worker {
            worker.signal_stop();
        }
    }

    /// Wait for the worker until `deadline`; an audio service that does not
    /// answer leaves it to the process exit.
    pub(super) fn finish_by(&mut self, deadline: Instant) {
        if let Some(worker) = &mut self.worker {
            worker.finish_by(deadline);
        }
    }

    /// The answer that came, when it changes the offer.
    fn take(&mut self) -> Option<SoundOffer> {
        let answer = take_outcomes(&self.outcomes).pop()?;
        self.asked = false;
        let changed = self.known != Some(answer);
        self.known = Some(answer);
        changed.then_some(answer)
    }
}

impl AppState {
    /// The sound sources a recording can take, as last read.
    pub(in crate::app::state) fn sound_offer(&self) -> SoundOffer {
        self.screen_tool.sound_offers.offer()
    }

    /// Read again which sound sources a recording can take, off the UI
    /// thread.
    pub(in crate::app::state) fn look_at_sound(&mut self) {
        let poster = self.host.handle().worker_poster();
        let notify = move || {
            if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                eprintln!("hexway: the sound sources read could not be reported: {error}");
            }
        };
        self.screen_tool.sound_offers.ask_with(notify, read_sound_offer);
    }

    /// Take the look's answer: a changed offer reaches the pre-record bar on
    /// show and Settings when open.
    pub(in crate::app::state::screen_tool) fn drain_sound_offer(&mut self) {
        let Some(offer) = self.screen_tool.sound_offers.take() else {
            return;
        };
        let stored = self.screen_tool.snap.record.tracks;
        let session = self.screen_tool.session.as_mut();
        let changed = session.and_then(|session| match &mut session.tool {
            ActiveTool::Snap(tool) => tool.offer_sound(offer, stored).then_some(session.bar_on),
            _ => None,
        });
        if let Some(index) = changed {
            self.draw_overlay(index);
        }
        self.refresh_settings_window();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SoundOffers;
    use crate::screen_tools::{MicrophoneAccess, SoundOffer, Track};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    const READY: SoundOffer = SoundOffer { microphone: MicrophoneAccess::Ready, system_sound: true };

    /// A look that waits for the test's word before it answers `READY`,
    /// counting each look.
    fn held_look(release: Receiver<()>, looks: &Arc<AtomicUsize>) -> impl Fn() -> SoundOffer + Send + 'static {
        let looks = Arc::clone(looks);
        move || {
            looks.fetch_add(1, Ordering::SeqCst);
            // A hang guard only: the test lets it go long before.
            let _ = release.recv_timeout(Duration::from_secs(60));
            READY
        }
    }

    #[test]
    fn before_the_first_answer_the_microphone_is_not_offered_and_nothing_is_said_of_why() {
        let offers = SoundOffers::default();
        assert_eq!(offers.offer(), SoundOffer::UNREAD);
        assert!(!offers.offer().has(Track::Microphone) && offers.offer().has(Track::SystemSound));
    }

    #[test]
    fn the_ui_reads_the_last_answer_at_once_while_a_look_hangs_and_one_look_waits_at_a_time() {
        let (signal, signals) = channel::<()>();
        let notify = move || {
            let _ = signal.send(());
        };
        let (release, released) = channel::<()>();
        let looks = Arc::new(AtomicUsize::new(0));
        let mut offers = SoundOffers::default();
        offers.ask_with(notify.clone(), held_look(released, &looks));
        offers.ask_with(notify.clone(), || panic!("no second look while one is out"));
        assert_eq!(offers.offer(), SoundOffer::UNREAD, "the look hangs; the UI reads what it has");
        assert_eq!(offers.take(), None, "nothing answered yet");
        release.send(()).expect("the look waits");
        signals.recv_timeout(Duration::from_secs(60)).expect("answered");
        assert_eq!(offers.take(), Some(READY), "a late answer changes the offer");
        assert_eq!((offers.offer(), looks.load(Ordering::SeqCst)), (READY, 1));
        offers.ask_with(notify, || panic!("the worker keeps the look it started with"));
        release.send(()).expect("the look waits");
        signals.recv_timeout(Duration::from_secs(60)).expect("answered");
        assert_eq!(offers.take(), None, "the same answer changes nothing");
        assert_eq!(looks.load(Ordering::SeqCst), 2);
    }
}
