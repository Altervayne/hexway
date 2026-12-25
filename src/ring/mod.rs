//! The quick ring's logic, pure std: where its cells sit (`geometry`, and
//! `signposts` for its name plates), which one a pointer aims at (`aim`), where a ring is drawn on its screen
//! (`place`) and what each press, move, key and release does while it is open
//! (`session`). It reads no clock and moves no pointer: events bring their
//! time and position, and the answer says what the host is to do.

// Submodules.
mod aim;
mod geometry;
mod place;
mod session;
mod signposts;

// What the drawing reads.
pub(crate) use aim::Aim;
pub(crate) use geometry::{CELL_CORNER, CELL_RADIUS, Cell, HUB_RADIUS, Layout, Point, Rect, Shape, slot_angle};
// What the host drives.
pub(crate) use place::Screen;
pub(crate) use signposts::{Form, Plate, SPOKE_START};
pub(crate) use session::{Answer, Choice, Event, Key, Leaf, Session, Slot};

// ##########
// # Guards #
// ##########

#[cfg(test)]
mod tests {
    // The cap counts the lines above a file's test module, for every `.rs`
    // file under this directory.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_ring_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/ring", MAXIMUM_CODE_LINES_PER_FILE);
    }

    #[test]
    fn no_ring_file_reaches_past_std() {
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
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ring");
        let mut files = Vec::new();
        crate::line_cap::rust_files_under(&directory, &mut files);
        assert!(files.iter().any(|path| path.parent() != Some(directory.as_path())), "the walk reached no subfolder");
        for path in &files {
            let contents = std::fs::read_to_string(path).expect("source file is readable");
            let shown = path.strip_prefix(&directory).unwrap_or(path).display();
            for word in &forbidden {
                assert!(!contents.contains(word.as_str()), "src/ring/{shown} names `{word}`");
            }
        }
    }
}
