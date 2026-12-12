//! The tray format's tests: payloads built byte for byte in the layouts
//! real senders write, then a corpus of hostile ones that must be refused
//! without a panic, a hang or a read past their end.

// Submodules.
mod admission_tests;
mod appbar_copy_tests;
mod appbar_exchange_tests;
mod appbar_query_tests;
mod badge_description_tests;
mod badge_grace_tests;
mod badge_tests;
mod forward_tests;
mod generation_tests;
mod hostile_tests;
mod layout_tests;
mod model_tests;
mod probe_tests;
mod role_tests;
mod section_fuzz_tests;
mod support;
mod thumb_bar_tests;
mod window_marks_tests;

#[test]
fn every_tray_file_stays_within_the_line_cap() {
    // Each file holds one part of the format; the cap counts the lines above
    // a file's test module.
    crate::line_cap::assert_code_lines_within("src/tray", 300);
}
