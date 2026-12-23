//! The thread a recording runs on, one per recording, named `record`. It
//! enters the multithreaded apartment first, and every COM object of the
//! recording (device, capture, writer, timer) is made, used and released on
//! it before it leaves the apartment; nothing raw or bound to the thread
//! crosses. Each outcome goes into a queue the UI thread drains on the
//! pending `WorkResultsReady` signal, which is never dropped. A stop sets a
//! flag the loop reads between steps and raises an event its clock waits on
//! beside each tick, so the thread wakes at once and finishes its file; a
//! pause and a discard are flags beside it. The last outcome wakes the UI
//! thread only after the thread is done, so the UI thread lets it go
//! without waiting (`try_finish`). An owner dropped before that waits for
//! it against a deadline: a thread still busy then is detached and named,
//! never joined forever. The session's end holds its stop and its end apart
//! (`session_stop`).

// -- Std Imports --
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::sync::{Arc, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Instant;

// -- Crate Imports --
use super::platform_host::PlatformHost;
use super::record_run::{RecordingHost, run_recording};
use super::session_stop::{DoneLatch, SessionStop};
use super::{RecordingCause, RecordingControls, RecordingOutcome, RecordingRequest};
use crate::app::request_worker::{OutcomeQueue, STOP_DEADLINE, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::platform::{ComApartment, RecordingFailure, RecordingStop, SystemEvent, WorkerPoster};
use crate::screen_tools::Track;

const WORKER_NAME: &str = "record";

/// A running recording. Dropping it stops the recording and waits up to the
/// stop deadline for its file.
pub(super) struct RecordingWorker {
    /// Read between the loop's steps.
    controls: Arc<RecordingControls>,
    /// Wakes the loop's wait at once.
    stop: RecordingStop,
    outcomes: OutcomeQueue<RecordingOutcome>,
    /// Receives one message as the thread's last act, after its apartment.
    done: Receiver<()>,
    /// Set at the same moment, for the session's end to wait on.
    latch: Arc<DoneLatch>,
    thread: Option<JoinHandle<()>>,
}

impl RecordingWorker {
    /// Start recording `request`; each outcome wakes the UI thread through
    /// `poster`.
    pub(super) fn spawn(request: RecordingRequest, poster: WorkerPoster) -> Result<RecordingWorker, WorkerSpawnError> {
        let notify = move || {
            if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                eprintln!("hexway: the recording's news could not be reported: {error}");
            }
        };
        RecordingWorker::spawn_with(request, notify, PlatformHost::new)
    }

    /// Start recording `request` on the host `make_host` makes on the new
    /// thread, given the stop; `notify` runs after each outcome.
    pub(super) fn spawn_with<Host: RecordingHost>(
        request: RecordingRequest,
        notify: impl Fn() + Send + 'static,
        make_host: impl FnOnce(RecordingStop) -> Result<Host, RecordingFailure> + Send + 'static,
    ) -> Result<RecordingWorker, WorkerSpawnError> {
        let refused = |reason: String| WorkerSpawnError::ThreadCreationFailed { worker_name: WORKER_NAME.to_owned(), reason };
        let stop = RecordingStop::new().map_err(|failure| refused(failure.to_string()))?;
        let controls = Arc::new(RecordingControls::default());
        let outcomes = outcome_queue();
        let (done_sender, done) = channel::<()>();
        let latch = Arc::new(DoneLatch::default());
        let (thread_controls, thread_stop, thread_outcomes) = (Arc::clone(&controls), stop.clone(), Arc::clone(&outcomes));
        let thread_latch = Arc::clone(&latch);
        let thread = thread::Builder::new()
            .name(WORKER_NAME.to_owned())
            .spawn(move || {
                let apartment = ComApartment::enter_multithreaded();
                // The last outcome wakes the UI thread only once the thread
                // is done, so taking it never waits for the thread.
                let mut report = |outcome: RecordingOutcome| {
                    let last = !matches!(outcome, RecordingOutcome::Started { .. });
                    thread_outcomes.lock().unwrap_or_else(PoisonError::into_inner).push(outcome);
                    if !last {
                        notify();
                    }
                };
                // The host and everything it opens drop inside this match,
                // before the apartment is left.
                match make_host(thread_stop) {
                    Ok(mut host) => run_recording(&request, &mut host, &thread_controls, &mut report),
                    Err(failure) => {
                        eprintln!("hexway: the recording did not start: {failure}");
                        report(RecordingOutcome::Failed { cause: RecordingCause::Engine(failure), kept: None });
                    }
                }
                drop(apartment);
                thread_latch.set();
                let _ = done_sender.send(());
                notify();
            })
            .map_err(|error| refused(error.to_string()))?;
        Ok(RecordingWorker { controls, stop, outcomes, done, latch, thread: Some(thread) })
    }

    /// What the session's end needs to stop the recording and wait for it.
    pub(super) fn session_stop(&self) -> SessionStop {
        SessionStop { controls: Arc::clone(&self.controls), stop: self.stop.clone(), done: Arc::clone(&self.latch) }
    }

    /// Ask the recording to stop and finish its file, without waiting.
    pub(super) fn signal_stop(&self) {
        self.controls.stop.store(true, Ordering::SeqCst);
        self.stop.raise();
    }

    /// Ask the recording to stop and remove its file, without waiting.
    pub(super) fn signal_discard(&self) {
        self.controls.discard.store(true, Ordering::SeqCst);
        self.signal_stop();
    }

    /// Pause the recording, or resume it.
    pub(super) fn set_paused(&self, paused: bool) {
        self.controls.pause.store(paused, Ordering::SeqCst);
    }

    /// Write `track`'s source as silence, or as it plays again.
    pub(super) fn set_muted(&self, track: Track, muted: bool) {
        self.controls.mute(track).store(muted, Ordering::SeqCst);
    }

    /// The partial file's size as last read.
    pub(super) fn bytes(&self) -> u64 {
        self.controls.bytes.load(Ordering::Relaxed)
    }

    /// The outcomes reported since the last look, oldest first.
    pub(super) fn answered(&self) -> Vec<RecordingOutcome> {
        take_outcomes(&self.outcomes)
    }

    /// Whether the thread is done, without waiting: once it said so, its
    /// handle is let go, joined when it has already ended.
    pub(super) fn try_finish(&mut self) -> bool {
        if self.thread.is_none() {
            return true;
        }
        match self.done.try_recv() {
            Ok(()) | Err(TryRecvError::Disconnected) => {
                if let Some(thread) = self.thread.take().filter(JoinHandle::is_finished) {
                    let _ = thread.join();
                }
                true
            }
            Err(TryRecvError::Empty) => false,
        }
    }

    /// Whether the thread was let go of, so nothing waits for it any more.
    #[cfg(test)]
    pub(super) fn let_go(&self) -> bool {
        self.thread.is_none()
    }

    /// The controls the thread reads.
    #[cfg(test)]
    pub(super) fn controls(&self) -> &RecordingControls {
        &self.controls
    }

    /// Wait for the thread until `deadline`, then join it, or detach it and
    /// say so when it is still busy.
    pub(super) fn finish_by(&mut self, deadline: Instant) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        let remaining = deadline.saturating_duration_since(Instant::now());
        match self.done.recv_timeout(remaining) {
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                let _ = thread.join();
            }
            Err(RecvTimeoutError::Timeout) => {
                eprintln!("hexway: the {WORKER_NAME} worker did not stop in time; leaving it to the process exit");
            }
        }
    }
}

impl Drop for RecordingWorker {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_DEADLINE);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::platform_host::PlatformHost;
    use super::super::record_clicks::ClickFeed;
    use super::super::record_run::RecordingHost;
    use super::super::record_sound::SoundFeed;
    use super::super::{RecordTo, RecordingOutcome, RecordingRequest};
    use super::RecordingWorker;
    use crate::platform::{
        ClockWake, EncoderProbe, RecordingFailure, RecordingSetup, RecordingStop, ScreenRecorder, ScreenRectangle,
        SoundDevice, enumerate_monitors,
    };
    use crate::screen_tools::{Tracks, VirtualRect};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    /// The real host, with the encoded size forced to half the area's, so
    /// the sink writer has to scale.
    struct HalfSize(PlatformHost);

    impl RecordingHost for HalfSize {
        type Engine = ScreenRecorder;

        fn folder(&mut self, place: &RecordTo) -> Option<PathBuf> {
            self.0.folder(place)
        }

        fn free_space(&mut self, folder: &Path) -> Option<u64> {
            self.0.free_space(folder)
        }

        fn screen_present(&mut self, screen: ScreenRectangle) -> bool {
            self.0.screen_present(screen)
        }

        fn probe(&mut self) -> Result<EncoderProbe, RecordingFailure> {
            self.0.probe()
        }

        fn lower_priority(&mut self) {
            self.0.lower_priority();
        }

        fn open(&mut self, setup: &RecordingSetup) -> Result<ScreenRecorder, RecordingFailure> {
            let (width, height) = setup.encoded;
            let half = RecordingSetup { encoded: ((width / 2) & !1, (height / 2) & !1), ..setup.clone() };
            self.0.open(&half)
        }

        fn start_sound(&mut self, device: SoundDevice) -> SoundFeed {
            self.0.start_sound(device)
        }

        fn start_clicks(&mut self) -> Result<Box<dyn ClickFeed>, RecordingFailure> {
            self.0.start_clicks()
        }

        fn wait_until(&mut self, due: Duration) -> Result<ClockWake, RecordingFailure> {
            self.0.wait_until(due)
        }

        fn now(&self) -> Duration {
            self.0.now()
        }
    }

    /// Record the whole primary screen for `seconds`, with the sound of
    /// `tracks`, on the host `make_host` makes, into `target\recording-test`;
    /// check the finished file and give its bytes.
    fn record_primary_screen<Host: RecordingHost>(
        word: &str,
        (seconds, tracks): (u64, Tracks),
        make_host: impl FnOnce(RecordingStop) -> Result<Host, RecordingFailure> + Send + 'static,
    ) -> Vec<u8> {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("recording-test");
        std::fs::create_dir_all(&folder).expect("a folder under target");
        let monitors = enumerate_monitors().expect("the screens");
        let primary = monitors.iter().find(|monitor| monitor.is_primary).expect("a primary screen").bounds;
        let area = VirtualRect { left: primary.left, top: primary.top, right: primary.right, bottom: primary.bottom };
        let stem = format!("{word} {}", std::process::id());
        let request = RecordingRequest {
            screen: primary,
            area,
            pointer: true,
            clicks: None,
            tracks,
            save_to: RecordTo::Chosen(folder.clone()),
            stem: stem.clone(),
        };
        let mut worker = RecordingWorker::spawn_with(request, || {}, make_host).expect("the worker starts");
        std::thread::sleep(Duration::from_secs(seconds));
        worker.signal_stop();
        worker.finish_by(Instant::now() + Duration::from_secs(10));
        let outcomes = worker.answered();
        assert!(matches!(outcomes.first(), Some(RecordingOutcome::Started { .. })), "{outcomes:?}");
        let Some(RecordingOutcome::Finished(file)) = outcomes.last() else { panic!("not finished: {outcomes:?}") };
        println!("recorded {} ({:.2} s of video)", file.path.display(), file.length.as_secs_f64());
        assert_eq!(file.path, folder.join(format!("{stem}.mp4")));
        assert!(file.length >= Duration::from_secs(seconds / 2), "{:?}", file.length);
        let bytes = std::fs::read(&file.path).expect("the finished file");
        assert_eq!(&bytes[4..8], b"ftyp", "an MP4 opens with its ftyp box");
        assert!(!folder.join(format!("{stem}.hexsnap-recording")).exists(), "no partial is left");
        bytes
    }

    #[test]
    fn a_test_never_makes_or_names_the_real_videos_folder() {
        let mut host = PlatformHost::new(RecordingStop::new().expect("an event")).expect("a timer");
        assert_eq!(host.folder(&RecordTo::Recordings("Screen Recordings".to_owned())), None);
        let chosen = PathBuf::from(r"C:\chosen");
        assert_eq!(host.folder(&RecordTo::Chosen(chosen.clone())), Some(chosen));
    }

    #[test]
    #[ignore = "records the primary screen for 2 s into target/; run by hand"]
    fn the_real_engine_records_the_primary_screen_into_a_finished_mp4() {
        record_primary_screen("Engine test", (2, Tracks::default()), PlatformHost::new);
    }

    #[test]
    #[ignore = "records the primary screen for 2 s at half size into target/; run by hand"]
    fn the_real_engine_scales_the_area_down_to_a_smaller_encoded_size() {
        record_primary_screen("Engine half-size test", (2, Tracks::default()), |stop| PlatformHost::new(stop).map(HalfSize));
    }

    /// The primary screen and the system's sound for 10 s. Play something
    /// with a beat, or a video with speech, while it runs; then play the file
    /// and check the sound is there and in step with the picture.
    ///
    /// ```text
    /// $l='F:\Dev\hexway\target\test-run.lock'; $mine=$false; while(-not $mine){ try { New-Item -ItemType File $l -ErrorAction Stop | Out-Null; $mine=$true } catch { Start-Sleep 30 } }; try { cargo test --release the_real_engine_records_ten_seconds_of_system_sound -- --ignored --nocapture } finally { Remove-Item $l }
    /// ```
    #[test]
    #[ignore = "records the primary screen and the system's sound for 10 s into target/; run by hand"]
    fn the_real_engine_records_ten_seconds_of_system_sound() {
        let tracks = Tracks { microphone: false, system_sound: true };
        let bytes = record_primary_screen("Engine sound test", (10, tracks), PlatformHost::new);
        assert!(bytes.windows(4).any(|word| word == b"soun"), "the file has a sound track");
    }

    /// The primary screen, the system's sound and the default microphone for
    /// 10 s. Play a video with speech and talk over it, clapping once in
    /// view; then play the file and check both are heard, in one track, in
    /// step with the picture.
    ///
    /// ```text
    /// $l='F:\Dev\hexway\target\test-run.lock'; $mine=$false; while(-not $mine){ try { New-Item -ItemType File $l -ErrorAction Stop | Out-Null; $mine=$true } catch { Start-Sleep 30 } }; try { cargo test --release the_real_engine_records_ten_seconds_of_the_microphone_over_the_system_s_sound -- --ignored --nocapture } finally { Remove-Item $l }
    /// ```
    #[test]
    #[ignore = "records the primary screen, the system's sound and the microphone for 10 s into target/; run by hand"]
    fn the_real_engine_records_ten_seconds_of_the_microphone_over_the_system_s_sound() {
        let tracks = Tracks { microphone: true, system_sound: true };
        let bytes = record_primary_screen("Engine microphone test", (10, tracks), PlatformHost::new);
        assert!(bytes.windows(4).any(|word| word == b"soun"), "the file has a sound track");
    }
}
