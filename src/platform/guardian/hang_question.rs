//! The question a guardian asks once the Hexway it watches stopped
//! responding: a Windows message box in Hexway's words with End and Wait,
//! Wait the default and what Esc and the close box answer, so a key pressed
//! by chance ends nothing. It runs on a thread of its own, so the guardian's
//! wait goes on looking, and wakes when that thread ends with the answer. A
//! hook on that thread names the box's two buttons as the box first
//! activates and keeps its window, so the guardian can close it once Hexway
//! responds again or ends, which answers Wait.

// -- Std Imports --
use std::cell::RefCell;
use std::os::windows::io::AsRawHandle;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::thread::{self, JoinHandle};

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HCBT_ACTIVATE, HHOOK, IDCANCEL, IDOK, MB_DEFBUTTON2, MB_ICONWARNING, MB_OKCANCEL, MB_SETFOREGROUND,
    MB_TOPMOST, MessageBoxW, PostMessageW, SetDlgItemTextW, SetWindowsHookExW, UnhookWindowsHookEx, WH_CBT, WM_CLOSE,
};
use windows::core::HSTRING;

/// The words of the question, in Hexway's language.
pub struct QuestionWords {
    pub title: String,
    pub question: String,
    pub end: String,
    pub wait: String,
}

/// What the person answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HangAnswer {
    /// End Hexway and bring back the Windows taskbar.
    End,
    /// Wait, or the box was closed.
    Wait,
}

/// The box's window once it activated, and whether the guardian closes it.
/// Each side writes its own and then reads the other's, so a close asked
/// before the box shows still reaches it.
#[derive(Default)]
struct QuestionBox {
    window: AtomicIsize,
    closing: AtomicBool,
}

/// Close the box whose raw bits are `window`, as its close box does.
fn close_box(window: isize) {
    // SAFETY: only posts; a box gone meanwhile fails the post.
    unsafe {
        let _ = PostMessageW(Some(HWND(window as *mut core::ffi::c_void)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
}

/// What the hook needs on the question's thread, taken at the activation.
struct Labels {
    hook: HHOOK,
    end: HSTRING,
    wait: HSTRING,
    shown: Arc<QuestionBox>,
}

thread_local! {
    static LABELS: RefCell<Option<Labels>> = const { RefCell::new(None) };
}

/// A question shown on its own thread. Dropping it closes the box and
/// never waits for its thread.
pub struct HangQuestion {
    thread: Option<JoinHandle<Option<HangAnswer>>>,
    shown: Arc<QuestionBox>,
}

impl HangQuestion {
    /// Show the question in `words`, or `None` when no thread could ask it.
    pub fn ask(words: QuestionWords) -> Option<HangQuestion> {
        let shown = Arc::new(QuestionBox::default());
        let shared = Arc::clone(&shown);
        let thread = thread::Builder::new()
            .name("guardian-question".to_owned())
            .spawn(move || ask_on_this_thread(words, shared))
            .ok()?;
        Some(HangQuestion { thread: Some(thread), shown })
    }

    /// The handle the guardian's wait is woken by once the answer is in.
    pub(super) fn handle(&self) -> Option<HANDLE> {
        self.thread.as_ref().map(|thread| HANDLE(thread.as_raw_handle()))
    }

    /// Close the box, which answers Wait.
    pub fn close(&self) {
        self.shown.closing.store(true, Ordering::SeqCst);
        let window = self.shown.window.load(Ordering::SeqCst);
        if window != 0 {
            close_box(window);
        }
    }

    /// The answer, once the wait said its thread ended: `None` when no box
    /// could be shown.
    pub fn answer(&mut self) -> Option<HangAnswer> {
        let answer = self.thread.take()?.join().ok().flatten();
        // The box is gone: a close from now on posts to no window.
        self.shown.window.store(0, Ordering::SeqCst);
        answer
    }
}

impl Drop for HangQuestion {
    fn drop(&mut self) {
        self.close();
    }
}

/// Ask on this thread, the hook in place first so the box's buttons read as
/// End and Wait from its first frame.
fn ask_on_this_thread(words: QuestionWords, shown: Arc<QuestionBox>) -> Option<HangAnswer> {
    // SAFETY: a hook on this thread only, its procedure in this program;
    // removed at the box's activation or below.
    let hook = unsafe { SetWindowsHookExW(WH_CBT, Some(label_box), None, GetCurrentThreadId()) }.ok()?;
    let (end, wait) = (HSTRING::from(words.end), HSTRING::from(words.wait));
    LABELS.with(|labels| *labels.borrow_mut() = Some(Labels { hook, end, wait, shown }));
    let style = MB_OKCANCEL | MB_DEFBUTTON2 | MB_ICONWARNING | MB_TOPMOST | MB_SETFOREGROUND;
    let (question, title) = (HSTRING::from(words.question), HSTRING::from(words.title));
    // SAFETY: no owner window; both strings outlive the call.
    let answer = unsafe { MessageBoxW(None, &question, &title, style) };
    if let Some(labels) = LABELS.with(|labels| labels.borrow_mut().take()) {
        // SAFETY: this thread's own hook, never activated.
        unsafe {
            let _ = UnhookWindowsHookEx(labels.hook);
        }
    }
    match answer {
        IDOK => Some(HangAnswer::End),
        IDCANCEL => Some(HangAnswer::Wait),
        _ => None,
    }
}

/// The hook on the question's thread: at the first activation, the box's,
/// it names the buttons, keeps the window, closes it when the guardian
/// already asked to, and removes itself.
unsafe extern "system" fn label_box(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HCBT_ACTIVATE as i32
        && let Some(labels) = LABELS.with(|labels| labels.borrow_mut().take())
    {
        let window = HWND(wparam.0 as *mut core::ffi::c_void);
        // SAFETY: the box about to activate, on this thread; this thread's
        // own hook, removed once.
        unsafe {
            let _ = SetDlgItemTextW(window, IDOK.0, &labels.end);
            let _ = SetDlgItemTextW(window, IDCANCEL.0, &labels.wait);
            let _ = UnhookWindowsHookEx(labels.hook);
        }
        labels.shown.window.store(wparam.0 as isize, Ordering::SeqCst);
        if labels.shown.closing.load(Ordering::SeqCst) {
            close_box(wparam.0 as isize);
        }
    }
    // SAFETY: passes the call on, as every hook does.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HangAnswer, HangQuestion, QuestionWords};
    use windows::Win32::Foundation::WAIT_OBJECT_0;
    use windows::Win32::System::Threading::WaitForSingleObject;

    fn words() -> QuestionWords {
        let word = |text: &str| text.to_owned();
        QuestionWords { title: word("Hexway"), question: word("Test question"), end: word("End"), wait: word("Wait") }
    }

    #[test]
    #[ignore = "shows a message box on the desktop for a moment"]
    fn a_question_closed_by_the_guardian_answers_wait_whenever_the_close_comes() {
        for close_at_once in [true, false] {
            let mut question = HangQuestion::ask(words()).expect("a question thread");
            if !close_at_once {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            question.close();
            let handle = question.handle().expect("its thread");
            // SAFETY: the question's thread handle, held open by `question`.
            assert_eq!(unsafe { WaitForSingleObject(handle, 10_000) }, WAIT_OBJECT_0, "the box closed");
            assert_eq!(question.answer(), Some(HangAnswer::Wait));
            assert_eq!(question.answer(), None, "answered once");
        }
    }
}
