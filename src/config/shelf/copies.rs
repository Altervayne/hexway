//! What the record says of Hexway's own copies: which stand for a file on the
//! shelf, and which left it and are still in their folder. A copy leaves by
//! the person's hand alone. One the shelf's file does not name, for whatever
//! reason, is no copy that left: it stays in the folder.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::record::{KEY_KIND, KEY_PATH, ShelfItem, ShelfRecord, TakenOff, same_path};

/// A copy of Hexway's own that left the shelf and is still in its folder. A
/// version that knows no such kind keeps its lines and shows nothing.
pub(super) const KIND_LEFT: &str = "left_copy";
/// Which file it was as it left, so that no other is ever taken for it.
pub(super) const KEY_MARK: &str = "mark";

/// A copy that left the shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftCopy {
    pub path: PathBuf,
    /// Which file it was then, when that could be told.
    pub mark: Option<String>,
}

fn name_of(path: &Path) -> Option<String> {
    path.file_name().map(|name| name.to_string_lossy().to_lowercase())
}

/// Whether `name` may be a short one Windows made for a longer.
fn may_be_short(name: &str) -> bool {
    name.split('~').skip(1).any(|after| after.starts_with(|digit: char| digit.is_ascii_digit()))
}

fn says(lines: &[String], name: &str) -> bool {
    lines.iter().any(|line| line.to_lowercase().contains(name))
}

impl ShelfRecord {
    /// The copies that left the shelf and are still to be cleared away.
    pub fn left_copies(&self) -> impl Iterator<Item = &LeftCopy> {
        self.items.iter().filter_map(|item| match item {
            ShelfItem::Left { copy, .. } => Some(copy),
            _ => None,
        })
    }

    /// The copy at `path` as it left the shelf, unless something on it, known
    /// to this version or not, may still name it, by whatever spelling.
    pub(super) fn has_let_go(&self, path: &Path) -> Option<&LeftCopy> {
        let name = name_of(path)?;
        let linked = self.files().filter_map(|file| name_of(&file.path)).any(|other| other == name || may_be_short(&other));
        let said = self.items.iter().any(|item| matches!(item, ShelfItem::Unknown(lines) if says(lines, &name)));
        self.left_copies().find(|left| same_path(&left.path, path)).filter(|_| !linked && !said)
    }

    /// Whether a copy, there or not, has the name `path` would give one: it is
    /// not given twice, as what is said of one would then be of the other.
    pub(super) fn names(&self, path: &Path) -> bool {
        let Some(name) = name_of(path) else {
            return true;
        };
        let is_it = |other: &Path| name_of(other).as_ref() == Some(&name);
        self.items.iter().any(|item| match item {
            ShelfItem::File { link, .. } => (link.own_copy && is_it(&link.path)) || same_path(&link.path, path),
            ShelfItem::Left { copy, .. } => is_it(&copy.path),
            ShelfItem::Unknown(lines) => says(lines, &name),
        })
    }

    /// The copy at `path` left the shelf, by the person's hand.
    pub(super) fn note_left(&mut self, path: &Path) {
        if ShelfRecord::holds(path) && !self.left_copies().any(|left| same_path(&left.path, path)) {
            // Last, so that no place on the shelf shifts.
            let lines = vec![format!("{KEY_KIND} = {KIND_LEFT}"), format!("{KEY_PATH} = {}", path.display())];
            self.items.push(ShelfItem::Left { copy: LeftCopy { path: path.to_path_buf(), mark: None }, lines });
        }
    }

    /// Note which file the copy at `path` was as it left.
    pub(super) fn mark_left(&mut self, path: &Path, mark: &str) {
        for item in &mut self.items {
            if let ShelfItem::Left { copy, lines } = item
                && copy.mark.is_none()
                && same_path(&copy.path, path)
            {
                copy.mark = Some(mark.to_owned());
                lines.push(format!("{KEY_MARK} = {mark}"));
            }
        }
    }

    /// Nothing is left to clear away at `path`. Returns whether there was.
    pub fn forget(&mut self, path: &Path) -> bool {
        let before = self.items.len();
        self.items.retain(|item| !matches!(item, ShelfItem::Left { copy, .. } if same_path(&copy.path, path)));
        self.items.len() != before
    }

    /// Forget every copy that left: they stay in the folder.
    pub(super) fn forget_left(&mut self) {
        self.items.retain(|item| !matches!(item, ShelfItem::Left { .. }));
    }

    /// `copy`, which Hexway made, stands for the file at `path` from now on, in
    /// its place. That file keeps a link of its own, before it, where another
    /// drop of it is still being copied (`again`). Returns whether it was on
    /// the shelf: the copy is nowhere on it otherwise.
    pub fn link_copy(&mut self, path: &Path, copy: &Path, again: bool) -> bool {
        let Some(at) = self.items.iter().position(|item| item.links_to(path)) else {
            return false;
        };
        let link = self.items[at].clone();
        self.items[at].link_to(copy);
        if again {
            self.items.insert(at, link);
        }
        true
    }
}

impl TakenOff {
    /// The copies of Hexway's own among them.
    pub fn own_copies(&self) -> impl Iterator<Item = &Path> {
        self.0.iter().filter_map(|(_, item)| match item {
            ShelfItem::File { link, .. } if link.own_copy => Some(link.path.as_path()),
            _ => None,
        })
    }

    /// `copy` stands for the file at `path` among them, as `link_copy` does on
    /// the shelf.
    pub fn link_copy(&mut self, path: &Path, copy: &Path, again: bool) {
        let Some(at) = self.0.iter().position(|(_, item)| item.links_to(path)) else {
            return;
        };
        let link = self.0[at].clone();
        self.0[at].1.link_to(copy);
        if again {
            // Put back after it, and so before it.
            self.0.insert(at + 1, link);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::record::ShelfRecord;
    use super::LeftCopy;
    use crate::config::decode::decode;
    use std::path::{Path, PathBuf};

    const NOON: i64 = 1_794_560_400;
    const FROM: &str = r"C:\Temp\a.png";
    const COPY: &str = r"C:\Hexway\shelf\a.png";

    fn read(text: &str) -> (ShelfRecord, bool) {
        ShelfRecord::read(&decode(text.as_bytes()).expect("text"))
    }

    fn written(record: &ShelfRecord) -> String {
        record.lines("; header").join("\n")
    }

    /// A shelf with a copy between two links.
    fn with_copy() -> ShelfRecord {
        let mut record = ShelfRecord::default();
        for path in [r"C:\Shelf\first", FROM, r"C:\last"] {
            assert!(record.put(Path::new(path), NOON));
        }
        assert!(record.link_copy(Path::new(FROM), Path::new(COPY), false));
        record
    }

    fn shown(record: &ShelfRecord) -> Vec<(String, bool)> {
        record.files().map(|file| (file.path.display().to_string(), file.own_copy)).collect()
    }

    #[test]
    fn a_copy_of_hexway_s_own_says_so_and_an_older_hexway_reads_it_as_any_file() {
        let mut record = with_copy();
        assert_eq!(shown(&record), [(r"C:\last".to_owned(), false), (COPY.to_owned(), true), (r"C:\Shelf\first".to_owned(), false)]);
        let text = written(&record);
        assert!(text.contains("[item.2]\nkind = file\npath = C:\\Hexway\\shelf\\a.png\nadded = 2026-11-13T09:00:00Z\nown_copy = yes\n\n[item.3]"), "{text}");
        assert_eq!(read(&text), (record.clone(), true));
        assert!(record.put(Path::new(COPY), NOON + 1) && shown(&record)[0] == (COPY.to_owned(), true), "moved to the front, still Hexway's");
        assert!(!read(&text.replace("own_copy = yes", "own_copy = perhaps")).0.files().any(|file| file.own_copy), "nothing else is a yes");
    }

    #[test]
    fn a_copy_that_leaves_is_noted_with_its_mark_until_it_comes_back_or_is_cleared_away() {
        let (copy, mut record) = (Path::new(COPY), with_copy());
        let (before, taken) = (record.clone(), record.links_to(&[copy.to_path_buf()]));
        assert!(record.remove(copy) && !record.has(copy));
        assert_eq!(record.has_let_go(copy), Some(&LeftCopy { path: copy.to_path_buf(), mark: None }));
        record.mark_left(copy, "1f-2");
        record.mark_left(copy, "another");
        assert_eq!(record.has_let_go(copy).and_then(|left| left.mark.as_deref()), Some("1f-2"), "as it was first told");
        let text = written(&record);
        assert!(text.ends_with("[item.3]\nkind = left_copy\npath = C:\\Hexway\\shelf\\a.png\nmark = 1f-2"), "{text}");
        assert_eq!(read(&text), (record.clone(), true));
        let mut undone = record.clone();
        undone.put_back(&taken);
        assert_eq!(undone, before);
        let mut again = record.clone();
        assert!(again.put(copy, NOON) && again.has_let_go(copy).is_none() && again.files().next().expect("it").own_copy, "dropped on the shelf again");
        assert!(record.remove(Path::new(r"C:\last")) && record.left_copies().count() == 1, "a link leaves nothing to clear");
        assert!(record.forget(copy) && !record.forget(copy) && record.left_copies().next().is_none());
    }

    #[test]
    fn a_copy_whose_link_is_not_on_the_shelf_is_neither_put_there_nor_said_to_have_left() {
        let mut record = ShelfRecord::default();
        assert!(!record.link_copy(Path::new(FROM), Path::new(COPY), true));
        assert_eq!(record, ShelfRecord::default());
    }

    #[test]
    fn a_file_dropped_again_while_it_is_copied_keeps_a_link_of_its_own() {
        let (from, copy, second) = (Path::new(FROM), Path::new(COPY), Path::new(r"C:\Hexway\shelf\a (2).png"));
        let mut record = ShelfRecord::default();
        record.put(from, NOON);
        let mut undo = record.links_to(&[from.to_path_buf()]);
        assert!(record.link_copy(from, copy, true));
        assert_eq!(shown(&record), [(FROM.to_owned(), false), (COPY.to_owned(), true)]);
        assert!(record.link_copy(from, second, false));
        let both = [(second.display().to_string(), true), (COPY.to_owned(), true)];
        assert_eq!(shown(&record), both);
        undo.link_copy(from, copy, true);
        undo.link_copy(from, second, false);
        let mut undone = ShelfRecord::default();
        undone.put_back(&undo);
        assert_eq!((shown(&undone), undo.own_copies().count()), (both.to_vec(), 2));
    }

    #[test]
    fn a_copy_named_by_another_spelling_or_maybe_by_a_short_name_has_not_left() {
        let left = |links: &[&str]| {
            let mut record = with_copy();
            record.remove(Path::new(COPY));
            links.iter().for_each(|link| assert!(record.put(Path::new(link), NOON), "{link}"));
            record.has_let_go(Path::new(COPY)).is_some()
        };
        assert!(left(&[]) && left(&[r"C:\b.png", r"C:\~$notes.docx"]));
        for other in [r"\\?\C:\Hexway\shelf\a.png", r"C:\HEXWAY~1\shelf\A.PNG", r"D:\a.png", r"C:\Hexway\shelf\APNG~1.PNG"] {
            assert!(!left(&[other]), "{other}");
        }
    }

    #[test]
    fn a_name_a_copy_has_or_had_is_not_free_until_it_is_cleared_away() {
        let at = |name: &str| PathBuf::from(r"C:\Hexway\shelf").join(name);
        let mut record = with_copy();
        assert!(record.names(&at("A.png")) && !record.names(&at("a (2).png")) && !record.names(&at("last")));
        record.remove(Path::new(COPY));
        assert!(record.names(&at("a.png")), "it left, and is still to be cleared away");
        record.forget(Path::new(COPY));
        assert!(!record.names(&at("a.png")));
        let (newer, _) = read("[item.1]\nkind = stack\nfiles = A.png, b.txt\n");
        assert!(newer.names(&at("a.png")) && !newer.names(&at("c.png")));
    }
}
