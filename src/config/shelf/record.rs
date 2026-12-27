//! The items on the shelf and what changes them, pure. The first is the one
//! put on it last.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::copies::{KEY_MARK, KIND_LEFT, LeftCopy};
use crate::config::decode::DecodedText;
use crate::config::ini::{IniSection, parse};
use crate::config::record_span::RecordHealth;
use crate::config::state_file::{format_instant, parse_instant};

const ITEM_PREFIX: &str = "item.";
pub(super) const KEY_KIND: &str = "kind";
pub(super) const KEY_PATH: &str = "path";
const KEY_ADDED: &str = "added";
const KEY_OWN_COPY: &str = "own_copy";
const OWN_COPY: &str = "yes";
const KIND_FILE: &str = "file";

/// A link to a file or a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelfFile {
    pub path: PathBuf,
    /// When it was put on the shelf, in seconds since 1970 UTC, when known.
    pub added: Option<i64>,
    /// It is a copy Hexway made in its own folder, and Hexway's to clear away.
    pub own_copy: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ShelfItem {
    /// `others` are the lines of its section this version does not know.
    File { link: ShelfFile, others: Vec<String> },
    /// A copy that left the shelf, with every line under its header.
    Left { copy: LeftCopy, lines: Vec<String> },
    /// An item of a kind this version does not know, as the lines under its
    /// header were read.
    Unknown(Vec<String>),
}

/// Everything on the shelf.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShelfRecord {
    pub(super) items: Vec<ShelfItem>,
}

/// Links taken off the shelf, each with the place it had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TakenOff(pub(super) Vec<(usize, ShelfItem)>);

impl ShelfRecord {
    /// The files on the shelf, the one put on it last first.
    pub fn files(&self) -> impl Iterator<Item = &ShelfFile> {
        self.items.iter().filter_map(|item| match item {
            ShelfItem::File { link, .. } => Some(link),
            _ => None,
        })
    }

    /// Whether `path` is on the shelf.
    pub fn has(&self, path: &Path) -> bool {
        self.files().any(|file| same_path(&file.path, path))
    }

    /// Whether the shelf can hold `path`: a whole one that its file carries.
    pub fn holds(path: &Path) -> bool {
        path.is_absolute() && path.to_str().is_some_and(|text| text == text.trim() && !text.contains(char::is_control))
    }

    /// Put `path` first, `now` being the instant. A path already on the shelf
    /// moves there with all that was kept of it, and a copy that had left it is
    /// its own again. Returns whether the shelf holds it.
    pub fn put(&mut self, path: &Path, now: i64) -> bool {
        if !ShelfRecord::holds(path) {
            return false;
        }
        let mut others = Vec::new();
        let mut own_copy = self.forget(path);
        self.items.retain_mut(|item| match item {
            ShelfItem::File { link, others: kept } if same_path(&link.path, path) => {
                own_copy |= link.own_copy;
                if others.is_empty() {
                    others = std::mem::take(kept);
                }
                false
            }
            _ => true,
        });
        self.items.insert(0, ShelfItem::File { link: ShelfFile { path: path.to_path_buf(), added: Some(now), own_copy }, others });
        true
    }

    /// Take the link to `path` off the shelf; a copy of Hexway's own is noted
    /// as one that left. Returns whether it was there.
    pub fn remove(&mut self, path: &Path) -> bool {
        let (before, mut own_copy) = (self.items.len(), false);
        self.items.retain(|item| match item {
            ShelfItem::File { link, .. } if same_path(&link.path, path) => {
                own_copy |= link.own_copy;
                false
            }
            _ => true,
        });
        let was_there = self.items.len() < before;
        if own_copy {
            self.note_left(path);
        }
        was_there
    }

    /// The links to `paths` as they are on the shelf now, for `put_back`.
    pub fn links_to(&self, paths: &[PathBuf]) -> TakenOff {
        let wanted = |item: &ShelfItem| matches!(item, ShelfItem::File { link, .. } if paths.iter().any(|path| same_path(&link.path, path)));
        TakenOff(self.items.iter().cloned().enumerate().filter(|(_, item)| wanted(item)).collect())
    }

    /// Put `links` back in their places. On a shelf that changed meanwhile the
    /// place is counted from its front, so what came since may stand before or
    /// among them; no link is lost. One that is on it again already stays where
    /// it is.
    pub fn put_back(&mut self, links: &TakenOff) {
        for (place, item) in &links.0 {
            if let ShelfItem::File { link, .. } = item {
                self.forget(&link.path);
            }
            if !matches!(item, ShelfItem::File { link, .. } if self.has(&link.path)) {
                self.items.insert((*place).min(self.items.len()), item.clone());
            }
        }
    }

    /// The record `text` holds, and whether all of it was read: not when a
    /// line is broken, an item lacks what its kind needs, or a section is none
    /// of the shelf's.
    pub(super) fn read(text: &DecodedText) -> (ShelfRecord, bool) {
        let mut faults = Vec::new();
        let document = parse(text, &mut faults);
        let spans = document.spans();
        let mut whole = faults.is_empty() && text.lines.iter().all(|line| line.is_valid());
        whole &= spans.iter().all(|span| span.health == RecordHealth::Intact) && document.sections().len() == spans.len();
        let mut items = Vec::new();
        for section in document.sections() {
            let end = spans.iter().map(|span| span.header_line).find(|line| *line > section.line_number);
            let numbered = (section.line_number + 1..).zip(&text.lines[section.line_number..end.map_or(text.lines.len(), |line| line - 1)]);
            // A line that did not read is no part of the item.
            let is_entry = |number: usize| section.entries().iter().any(|entry| entry.line_number == number);
            let read = numbered.filter(|(number, line)| is_entry(*number) || line.text.trim().is_empty() || line.text.trim_start().starts_with([';', '#']));
            let mut lines: Vec<(usize, String)> = read.map(|(number, line)| (number, line.text.clone())).collect();
            while lines.last().is_some_and(|(_, line)| line.trim().is_empty()) {
                lines.pop();
            }
            match read_item(section, lines) {
                Some(item) => items.push(item),
                None => whole = false,
            }
        }
        (ShelfRecord { items }, whole)
    }

    /// The lines that hold this record under `header`.
    pub(super) fn lines(&self, header: &str) -> Vec<String> {
        let mut lines = vec![header.to_owned()];
        for (index, item) in self.items.iter().enumerate() {
            // A section is numbered again by where it stands. The lines this
            // version does not know stay as they were read.
            lines.extend([String::new(), format!("[{ITEM_PREFIX}{}]", index + 1)]);
            let kept = match item {
                ShelfItem::File { link, others } => {
                    lines.extend([format!("{KEY_KIND} = {KIND_FILE}"), format!("{KEY_PATH} = {}", link.path.display())]);
                    lines.extend(link.added.and_then(format_instant).map(|added| format!("{KEY_ADDED} = {added}")));
                    lines.extend(link.own_copy.then(|| format!("{KEY_OWN_COPY} = {OWN_COPY}")));
                    others
                }
                ShelfItem::Left { lines: kept, .. } | ShelfItem::Unknown(kept) => kept,
            };
            lines.extend(kept.iter().cloned());
        }
        lines
    }
}

/// The item `section` is, `lines` being those under its header, each with its
/// number.
fn read_item(section: &IniSection, mut lines: Vec<(usize, String)>) -> Option<ShelfItem> {
    let prefix = section.name.get(..ITEM_PREFIX.len())?;
    if !prefix.eq_ignore_ascii_case(ITEM_PREFIX) {
        return None;
    }
    let kind = &section.entry(KEY_KIND)?.value;
    let path = section.entry(KEY_PATH).map(|entry| PathBuf::from(&entry.value));
    if !kind.eq_ignore_ascii_case(KIND_FILE) {
        let lines = lines.into_iter().map(|(_, line)| line).collect();
        return Some(match path.filter(|_| kind.eq_ignore_ascii_case(KIND_LEFT)) {
            Some(path) => ShelfItem::Left { copy: LeftCopy { path, mark: section.entry(KEY_MARK).map(|entry| entry.value.clone()) }, lines },
            None => ShelfItem::Unknown(lines),
        });
    }
    let path = path?;
    let added = section.entry(KEY_ADDED).and_then(|entry| parse_instant(&entry.value));
    let own = section.entry(KEY_OWN_COPY).filter(|entry| entry.value.eq_ignore_ascii_case(OWN_COPY)).map(|entry| entry.line_number);
    let [kind, place, since] = [KEY_KIND, KEY_PATH, KEY_ADDED].map(|key| section.entry(key).map(|entry| entry.line_number));
    let known = [kind, place, since, own];
    lines.retain(|(number, line)| !known.contains(&Some(*number)) && !line.trim().is_empty());
    let others = lines.into_iter().map(|(_, line)| line).collect();
    path.is_absolute().then_some(ShelfItem::File { link: ShelfFile { path, added, own_copy: own.is_some() }, others })
}

impl ShelfItem {
    pub(super) fn links_to(&self, path: &Path) -> bool {
        matches!(self, ShelfItem::File { link, .. } if same_path(&link.path, path))
    }

    /// Have it link to `copy`, one of Hexway's own.
    pub(super) fn link_to(&mut self, copy: &Path) {
        if let ShelfItem::File { link, .. } = self {
            (link.path, link.own_copy) = (copy.to_path_buf(), true);
        }
    }
}

/// Whether two paths name the same file, as Windows compares names.
pub(super) fn same_path(one: &Path, other: &Path) -> bool {
    one == other || one.to_string_lossy().to_lowercase() == other.to_string_lossy().to_lowercase()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ShelfFile, ShelfRecord};
    use crate::config::decode::decode;
    use std::path::{Path, PathBuf};

    const NOON: i64 = 1_794_560_400;

    fn names(record: &ShelfRecord) -> Vec<String> {
        record.files().map(|file| file.path.file_name().expect("a name").to_string_lossy().into_owned()).collect()
    }

    fn read(text: &str) -> (ShelfRecord, bool) {
        ShelfRecord::read(&decode(text.as_bytes()).expect("text"))
    }

    fn three() -> ShelfRecord {
        let mut record = ShelfRecord::default();
        for (index, name) in ["a.txt", "b.png", "c"].into_iter().enumerate() {
            assert!(record.put(&Path::new(r"C:\Shelf").join(name), NOON + index as i64));
        }
        record
    }

    #[test]
    fn what_is_put_on_the_shelf_last_comes_first_and_a_file_is_on_it_once() {
        let mut record = three();
        assert_eq!(names(&record), ["c", "b.png", "a.txt"]);
        assert!(record.put(Path::new(r"c:\shelf\A.TXT"), NOON + 9));
        assert_eq!(names(&record), ["A.TXT", "c", "b.png"], "moved, not added twice");
    }

    #[test]
    fn the_record_reads_back_as_it_was_whatever_a_name_holds() {
        let mut record = three();
        for name in ["; draft [2] = \u{e9}t\u{e9}.docx", "=x.txt", "#1.csv"] {
            assert!(record.put(&Path::new(r"\\server\share").join(name), NOON));
        }
        let text = record.lines("; header").join("\r\n");
        assert_eq!(read(&text), (record.clone(), true), "{text}");
        assert_eq!(record.files().next(), Some(&ShelfFile { path: PathBuf::from(r"\\server\share\#1.csv"), added: Some(NOON), own_copy: false }));
    }

    #[test]
    fn a_path_the_file_cannot_hold_is_refused() {
        let mut record = ShelfRecord::default();
        for path in ["notes.txt", r"\notes.txt", "", "C:\\a\nb", r"C:\ends in a space "] {
            assert!(!record.put(Path::new(path), NOON), "{path:?}");
        }
        assert_eq!(record, ShelfRecord::default());
    }

    #[test]
    fn a_kind_this_version_does_not_know_keeps_its_lines_and_its_place() {
        let text = "[item.1]\nkind = file\npath = C:\\a.txt\n\n[item.7]\n; a newer Hexway's\nkind = note\ntext = call back = 5\n\n[item.9]\nkind = file\npath = C:\\b.txt\n";
        let (mut record, whole) = read(text);
        assert!(whole);
        assert_eq!(names(&record), ["a.txt", "b.txt"], "it is not shown");
        assert!(record.put(Path::new(r"C:\c.txt"), NOON));
        let written = record.lines("; header").join("\n");
        assert!(written.contains("[item.3]\n; a newer Hexway's\nkind = note\ntext = call back = 5\n\n[item.4]"), "{written}");
        assert_eq!(read(&written).0, record);
    }

    #[test]
    fn a_file_keeps_the_lines_this_version_does_not_know_wherever_it_goes() {
        let text = "[item.1]\nkind = file\n; from a newer Hexway\ncolor = red\npath = C:\\a.txt\nadded = 2026-11-13T12:00:00Z\npinned = yes\n\n[item.2]\nkind = file\npath = C:\\b.txt\n";
        let (mut record, whole) = read(text);
        assert!(whole);
        let others = "; from a newer Hexway\ncolor = red\npinned = yes";
        let written = |record: &ShelfRecord| record.lines("; header").join("\n");
        assert!(written(&record).contains(&format!("{others}\n\n[item.2]")), "{}", written(&record));
        assert!(record.put(Path::new(r"C:\b.txt"), NOON) && record.put(Path::new(r"C:\A.TXT"), NOON));
        assert!(written(&record).contains(&format!("{others}\n\n[item.2]")), "{}", written(&record));
        assert_eq!(read(&written(&record)).0, record);
        let (before, taken) = (record.clone(), record.links_to(&[PathBuf::from(r"C:\a.txt")]));
        assert!(record.remove(Path::new(r"C:\a.txt")));
        record.put_back(&taken);
        assert_eq!(record, before, "an undo included");
    }

    #[test]
    fn a_link_taken_off_comes_back_in_its_place_beside_what_came_since() {
        let mut record = three();
        let before = record.clone();
        let taken = record.links_to(&[PathBuf::from(r"C:\Shelf\B.PNG")]);
        assert!(record.remove(Path::new(r"C:\Shelf\B.PNG")) && !record.remove(Path::new(r"C:\Shelf\b.png")));
        assert_eq!(names(&record), ["c", "a.txt"]);
        let mut since = record.clone();
        record.put_back(&taken);
        assert_eq!(record, before);
        record.put_back(&taken);
        assert_eq!(record, before, "never twice");
        assert!(since.put(Path::new(r"C:\new"), NOON));
        since.put_back(&taken);
        assert_eq!(names(&since), ["new", "b.png", "c", "a.txt"]);
    }

    #[test]
    fn a_record_with_a_broken_part_says_so_and_keeps_the_rest() {
        let good = "[item.1]\nkind = file\npath = C:\\a.txt\n";
        assert!(read(good).1);
        for broken in [
            "[item.2]\nkind = file\n",
            "[item.2]\nkind = file\npath = a.txt\n",
            "[item.2]\npath = C:\\b.txt\n",
            "[item.1]\nkind = file\npath = C:\\b.txt\n",
            "[item.2\nkind = file\npath = C:\\b.txt\n",
            "[other]\nkind = file\n",
        ] {
            let (record, whole) = read(&format!("{good}{broken}"));
            assert_eq!((names(&record), whole), (vec!["a.txt".to_owned()], false), "{broken}");
        }
    }
}
