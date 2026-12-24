//! Windows' answers carried the whole way for a test: from a reader's own
//! thread, through a real hidden host and its message loop, to the event's
//! handler. For one caller: its answers are the process's.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_PRESENTATION_MODE};

// -- Crate Imports --
use super::state_asks::presents;
use super::state_reader::StateReader;
use crate::platform::input::{KeyEvent, MouseEvent};
use crate::platform::message_loop::{CloseSource, WindowEventHandler, request_exit, run_message_loop};
use crate::platform::system_event::SystemEvent;
use crate::platform::window::{PhysicalSize, TimerId, WindowHandle};
use crate::platform::window_roles::create_host_window;
use crate::platform::worker_wakeup::WorkerMessage;

/// Asks again and looks at the time meanwhile: a busy PC can hold one answer
/// past the time it is trusted for.
const AGAIN_TIMER: TimerId = TimerId(1);
const AGAIN_EVERY: Duration = Duration::from_millis(200);
const LONG: Duration = Duration::from_secs(20);

/// Whether Windows says the person presents.
static PRESENTS: AtomicBool = AtomicBool::new(false);
static READER: StateReader = StateReader::new(|| {
    Some(if PRESENTS.load(Ordering::SeqCst) { QUNS_PRESENTATION_MODE } else { QUNS_ACCEPTS_NOTIFICATIONS })
});

struct Listener<'a, Hear: FnMut(bool)> {
    host: WindowHandle,
    /// What Windows says next, each once the one before was heard.
    left: &'a [bool],
    hear: Hear,
    began: Instant,
}

impl<Hear: FnMut(bool)> Listener<'_, Hear> {
    fn say_next(&mut self) {
        let Some((next, left)) = self.left.split_first() else {
            return request_exit();
        };
        self.left = left;
        PRESENTS.store(*next, Ordering::SeqCst);
        READER.ask(self.host.worker_poster());
    }
}

impl<Hear: FnMut(bool)> WindowEventHandler for Listener<'_, Hear> {
    fn on_system_event(&mut self, event: SystemEvent) {
        if event == SystemEvent::PresentingRead {
            (self.hear)(READER.last().is_some_and(presents));
            self.say_next();
        }
    }

    fn on_timer(&mut self, _: WindowHandle, _: TimerId) {
        READER.ask(self.host.worker_poster());
        if self.began.elapsed() > LONG {
            request_exit();
        }
    }

    fn on_redraw(&mut self, _: WindowHandle) {}
    fn on_worker_message(&mut self, _: WindowHandle, _: WorkerMessage) {}
    fn on_resize(&mut self, _: WindowHandle, _: PhysicalSize, _: u32) {}
    fn on_mouse_input(&mut self, _: WindowHandle, _: MouseEvent) {}
    fn on_key_input(&mut self, _: WindowHandle, _: KeyEvent) {}
    fn on_activation_changed(&mut self, _: WindowHandle, _: bool, _: Option<WindowHandle>) {}
    fn on_close_requested(&mut self, _: WindowHandle, _: CloseSource) {}
}

/// Have Windows say each of `said`, and `hear` what the host's event brings;
/// it stops short of the last when one is not heard in time.
pub(crate) fn hear_presenting(said: &[bool], hear: impl FnMut(bool)) {
    let host = create_host_window().expect("a Hexway host");
    let mut listener = Listener { host: host.handle(), left: said, hear, began: Instant::now() };
    host.handle().start_interval_timer(AGAIN_TIMER, AGAIN_EVERY).expect("a timer");
    listener.say_next();
    run_message_loop(&mut listener).expect("the loop runs");
}
