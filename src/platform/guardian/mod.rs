//! Hexway's guardian, `hexway.exe --guardian`: a small process that watches
//! one Hexway and puts the Windows taskbar back when that Hexway ends while
//! holding it. On the guardian's side: the mutex that allows one per Hexway,
//! the Hexway opened to wait on its end and to end it on the person's
//! choice, the hidden host its wait sleeps on, the looks at Hexway's threads
//! and the question once they stopped responding. On Hexway's side:
//! starting it, telling it the taskbar was given back, hearing it end, the
//! mark of work that waits on Explorer, which a guardian spares a while, and
//! the hang a debug build can be forced into.

// Submodules.
mod guardian_host;
mod guardian_mutex;
mod guardian_process;
mod hang_look;
mod hang_question;
mod hang_test;
mod shell_work_mark;
mod watched_hexway;

pub use guardian_host::{GuardWake, GuardianHost};
pub use guardian_mutex::GuardianMutex;
pub use guardian_process::GuardianProcess;
pub use hang_look::look_at_threads;
pub use hang_question::{HangAnswer, HangQuestion, QuestionWords};
pub use hang_test::{HangTestThread, hang_ask_forced, hang_for_test};
pub use shell_work_mark::ShellWorkMark;
pub use watched_hexway::WatchedHexway;
