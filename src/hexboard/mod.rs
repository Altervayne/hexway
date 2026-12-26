//! The clipboard history's logic, pure std: what an item is (`item`), what
//! kind a copy is (`classify`), when two copies are one (`dedupe`), when a capture
//! only repeats the last (`repeats`), what a
//! query finds (`search`, over the list of `listed`), what the limits remove
//! (`retention`), when an item may be pasted (`paste_plan`) and the clipboard
//! formats read and written as bytes (`formats`). Those bytes come
//! from any program, so every length and offset is checked before it is used.
//! Its only other dependencies are the search fold and the digest.

// Submodules.
mod classify;
mod dedupe;
mod formats;
mod item;
mod listed;
mod paste_plan;
mod repeats;
#[cfg_attr(not(test), expect(dead_code, reason = "nothing pins an item yet"))]
mod retention;
mod search;

pub use classify::{CLASSIFIER, Offered, classify, reclassify};
pub use dedupe::{Markup, files_key, image_key, move_to_front, rich_key, text_key};
pub use formats::{dib, drop_files, html_format};
pub use item::{FILE_NAMES_KEPT, Item, Kind, app_name, head_of, names_of, source_name};
pub use listed::Listed;
pub use paste_plan::{Front, NotPasted, PasteFacts, PasteStep, plan_paste};
pub use repeats::Repeats;
pub use retention::{Limits, plan_retention};

// ##########
// # Guards #
// ##########

#[cfg(test)]
mod tests {
    // The cap counts the lines above a file's test module, for every `.rs`
    // file under this directory.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_hexboard_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/hexboard", MAXIMUM_CODE_LINES_PER_FILE);
    }

    #[test]
    fn no_hexboard_file_reaches_past_std() {
        // Built from parts, so this file does not name what it forbids.
        let forbidden = [
            ["windows", "::"],
            ["uns", "afe"],
            ["crate::", "platform"],
            ["crate::", "ui"],
            ["crate::", "render"],
            ["crate::", "app"],
        ]
        .map(|parts| parts.concat());
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/hexboard");
        let mut files = Vec::new();
        crate::line_cap::rust_files_under(&directory, &mut files);
        assert!(files.iter().any(|path| path.parent() != Some(directory.as_path())), "the walk reached no subfolder");
        for path in &files {
            let contents = std::fs::read_to_string(path).expect("source file is readable");
            let shown = path.strip_prefix(&directory).unwrap_or(path).display();
            for word in &forbidden {
                assert!(!contents.contains(word.as_str()), "src/hexboard/{shown} names `{word}`");
            }
        }
    }
}
