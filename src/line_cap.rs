//! The line cap the layer guards share: every `.rs` file under a directory,
//! subfolders included, holds at most a given number of lines above its test
//! module, so a decomposed file cannot silently regrow into a monolith. A new
//! file is covered without being listed.

// -- Std Imports --
use std::path::{Path, PathBuf};

// The test module is an unindented `#[cfg(test)]` on `mod tests`, on one line
// or two. Any other `#[cfg(test)]` item counts as code.
const TEST_ATTRIBUTE: &str = "#[cfg(test)]";

/// The lines above a file's test module, or every line when it has none.
pub(crate) fn code_line_count(contents: &str) -> usize {
    let lines: Vec<&str> = contents.lines().collect();
    (0..lines.len())
        .find(|&index| starts_test_module(&lines[index..]))
        .unwrap_or(lines.len())
}

fn starts_test_module(lines: &[&str]) -> bool {
    match lines {
        [attribute, module, ..] if *attribute == TEST_ATTRIBUTE && is_test_module(module) => true,
        [line, ..] => line
            .strip_prefix(TEST_ATTRIBUTE)
            .is_some_and(|rest| is_test_module(rest.trim_start())),
        [] => false,
    }
}

fn is_test_module(line: &str) -> bool {
    matches!(line.trim_end(), "mod tests {" | "mod tests;")
}

/// Every `.rs` file under `directory`, subfolders included.
pub(crate) fn rust_files_under(directory: &Path, files: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(directory).expect("source directory is readable");
    for entry in entries {
        let path = entry.expect("source directory entry is readable").path();
        if path.is_dir() {
            rust_files_under(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// Assert the cap for every file under `relative_directory` (from the crate
/// root, such as `src/ui`), which must have at least one subfolder file, so
/// the recursion is known to reach them.
pub(crate) fn assert_code_lines_within(relative_directory: &str, cap: usize) {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative_directory);
    let mut files = Vec::new();
    rust_files_under(&directory, &mut files);
    assert!(
        files
            .iter()
            .any(|path| path.parent() != Some(directory.as_path())),
        "no .rs file found in a subfolder of {relative_directory}, so the recursion checked nothing"
    );
    for path in &files {
        let contents = std::fs::read_to_string(path).expect("source file is readable");
        let shown = path.strip_prefix(&directory).unwrap_or(path).display();
        let code_line_count = code_line_count(&contents);
        assert!(
            code_line_count <= cap,
            "{relative_directory}/{shown} has {code_line_count} lines above its tests, over the \
             cap of {cap}"
        );
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::code_line_count;

    #[test]
    fn line_cap_counts_past_a_stray_test_attribute() {
        let contents = "//! A module.\n\
                        #[cfg(test)]\n\
                        fn helper() {}\n\
                        fn code() {}\n\
                        \n\
                        #[cfg(test)]\n\
                        mod tests {\n\
                        }\n";
        assert_eq!(code_line_count(contents), 5);
        assert_eq!(
            code_line_count("fn a() {}\n#[cfg(test)]\nfn helper() {}\n"),
            3
        );
        assert_eq!(code_line_count("fn a() {}\n#[cfg(test)]\nmod tests;\n"), 1);
        assert_eq!(
            code_line_count("fn a() {}\n#[cfg(test)] mod tests {\n}\n"),
            1
        );
        assert_eq!(
            code_line_count("fn a() {\n    #[cfg(test)]\n    mod tests {}\n}\n"),
            4
        );
    }
}
