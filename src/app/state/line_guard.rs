//! The line cap on `AppState`'s files: each holds one concern, and every `.rs`
//! file in this directory stays within 250 lines, a new one covered without
//! being listed.

const MAXIMUM_LINES_PER_FILE: usize = 250;

#[test]
fn every_state_file_stays_within_the_line_cap() {
    let state_directory = concat!(env!("CARGO_MANIFEST_DIR"), "/src/app/state");
    let entries = std::fs::read_dir(state_directory).expect("state directory is readable");
    let mut checked_file_count = 0;
    for entry in entries {
        let path = entry.expect("state directory entry is readable").path();
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let contents = std::fs::read_to_string(&path).expect("state file is readable");
        let file_name = path.file_name().unwrap_or_default().to_string_lossy();
        let line_count = contents.lines().count();
        assert!(
            line_count <= MAXIMUM_LINES_PER_FILE,
            "src/app/state/{file_name} has {line_count} lines, over the cap of \
             {MAXIMUM_LINES_PER_FILE}"
        );
        checked_file_count += 1;
    }
    assert!(
        checked_file_count > 0,
        "no .rs file found in {state_directory}, so the line cap checked nothing"
    );
}
