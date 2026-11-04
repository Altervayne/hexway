//! Every shortcut Hexway and its modules answer, as static tables, pure std
//! over the settings types: no window, no drawing, no state. The global
//! table (`globals`) holds the chords registered with Windows in the order
//! that settles a clash, and the Print Screen switch among them; the tool
//! table (`tools`) holds the keys the screen
//! tools hear while open. What a shortcut holds now, and whether it is
//! registered, is the application's to resolve from these.

// Submodules.
mod def;
mod globals;
#[cfg(test)]
mod invariants_tests;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing lists the tool keys yet"))]
mod tools;

// Re-exported for the registry in `app` and, later, the lists in `ui`.
#[cfg_attr(not(test), expect(unused_imports, reason = "only the tables' own tests read the definitions"))]
pub(crate) use def::{Binding, KeyFile, KeyRef, Rebindable, Scope, ShortcutDef, ToolScope};
pub(crate) use globals::{GLOBALS, GlobalShortcut};
#[cfg_attr(not(test), expect(unused_imports, reason = "nothing lists the tool keys yet"))]
pub(crate) use tools::TOOL_KEYS;

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one table or the types they share; the cap counts the
    // lines above a file's test module, for every `.rs` file under this
    // directory.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_shortcuts_file_stays_within_the_line_cap() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shortcuts");
        let mut files = Vec::new();
        crate::line_cap::rust_files_under(&directory, &mut files);
        assert!(files.len() > 1, "the walk found no table file");
        for path in &files {
            let contents = std::fs::read_to_string(path).expect("source file is readable");
            let shown = path.strip_prefix(&directory).unwrap_or(path).display();
            let code_lines = crate::line_cap::code_line_count(&contents);
            assert!(
                code_lines <= MAXIMUM_CODE_LINES_PER_FILE,
                "src/shortcuts/{shown} has {code_lines} code lines, over the cap of {MAXIMUM_CODE_LINES_PER_FILE}"
            );
        }
    }

    #[test]
    fn no_shortcuts_file_reaches_past_the_settings_types() {
        // Every path into the crate names one of these; a grouped path is
        // refused, so none hides behind a brace. The line cap's helpers
        // exist only under test. Built from parts, so this file does not
        // name what it checks for.
        let root = ["crate", "::"].concat();
        let allowed = ["config::", "screen_tools::Mode", "line_cap::"];
        let forbidden = [["windows", "::"], ["uns", "afe"], ["super::", "super"]].map(|parts| parts.concat());
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shortcuts");
        let mut files = Vec::new();
        crate::line_cap::rust_files_under(&directory, &mut files);
        assert!(files.len() > 1, "the walk found no table file");
        for path in &files {
            let contents = std::fs::read_to_string(path).expect("source file is readable");
            let shown = path.strip_prefix(&directory).unwrap_or(path).display();
            for (index, _) in contents.match_indices(root.as_str()) {
                let rest = &contents[index + root.len()..];
                let line = rest.lines().next().unwrap_or_default();
                assert!(allowed.iter().any(|path| rest.starts_with(path)), "src/shortcuts/{shown} names `{root}{line}`");
            }
            for word in &forbidden {
                assert!(!contents.contains(word.as_str()), "src/shortcuts/{shown} names `{word}`");
            }
        }
    }
}
