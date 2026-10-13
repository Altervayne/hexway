//! A panic in a callback Windows calls must never cross back into Windows:
//! unwinding out of an `extern "system"` function aborts the process, and
//! with it every chance to give the Windows taskbar back. Each callback that
//! reads another process's input runs its work here and, when it panicked,
//! answers as if nothing came and stops what it serves.

// -- Std Imports --
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Run `work`, or `None` when it panicked. The panic hook has run by then.
pub(super) fn caught<T>(work: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(work)).ok()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::caught;

    #[test]
    fn a_panic_comes_back_as_nothing_and_work_as_its_value() {
        assert_eq!(caught(|| 7), Some(7));
        let panicked: Option<u32> = caught(|| panic!("a callback that fails"));
        assert_eq!(panicked, None);
    }
}
