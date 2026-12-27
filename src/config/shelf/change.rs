//! What a person does to the shelf, as one change made twice: at once to the
//! record that shows, and by the settings writer to the one in its file.

// -- Std Imports --
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::record::{ShelfRecord, TakenOff};

/// The most files the shelf holds.
pub const MOST_SHELF_FILES: usize = 50;

/// One change of the shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShelfChange {
    /// These files and folders go first, in this order, `now` being the
    /// instant in seconds since 1970 UTC.
    Put { paths: Vec<PathBuf>, now: i64 },
    /// The links to these go, and no other: not one another program put in
    /// the file, which the person has not seen.
    Remove(Vec<PathBuf>),
    /// These links are where they were: what an undo asks for.
    PutBack(TakenOff),
    /// The copy Hexway made of the file at `from` stands for it, which keeps a
    /// link of its own where another drop of it is still being copied.
    LinkCopy { from: PathBuf, copy: PathBuf, again: bool },
    /// This copy came once the person had taken its file off the shelf.
    LeaveCopy(PathBuf),
    /// Which files these copies were as they left.
    MarkLeft(Vec<(PathBuf, String)>),
    /// These copies left the shelf and its folder.
    Forget(Vec<PathBuf>),
    /// All of these, in this order.
    Several(Vec<ShelfChange>),
}

/// What became of the paths a change puts on the shelf.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Taken {
    /// How many are on the shelf now, those that were already on it included.
    pub kept: usize,
    /// How many were left out as the shelf was full.
    pub over: usize,
    /// How many the shelf cannot hold: not a whole path, or one its file
    /// cannot carry.
    pub refused: usize,
}

impl ShelfChange {
    /// Make this change to `record`.
    pub fn apply(&self, record: &mut ShelfRecord) -> Taken {
        match self {
            ShelfChange::Put { paths, now } => put_all(record, paths, *now),
            ShelfChange::Remove(paths) => {
                for path in paths {
                    record.remove(path);
                }
                Taken::default()
            }
            ShelfChange::PutBack(links) => {
                record.put_back(links);
                Taken::default()
            }
            ShelfChange::LinkCopy { from, copy, again } => {
                record.link_copy(from, copy, *again);
                Taken::default()
            }
            ShelfChange::LeaveCopy(copy) => {
                record.note_left(copy);
                Taken::default()
            }
            ShelfChange::MarkLeft(marks) => {
                for (copy, mark) in marks {
                    record.mark_left(copy, mark);
                }
                Taken::default()
            }
            ShelfChange::Several(changes) => changes.iter().map(|change| change.apply(record)).last().unwrap_or_default(),
            ShelfChange::Forget(copies) => {
                for copy in copies {
                    record.forget(copy);
                }
                Taken::default()
            }
        }
    }
}

/// Put `paths` first. The first new one a full shelf turns away ends the look
/// at them: that one and all after it count as over, whatever they are, so a
/// long list is not compared to its end.
fn put_all(record: &mut ShelfRecord, paths: &[PathBuf], now: i64) -> Taken {
    let (mut taken, mut going) = (Taken::default(), Vec::<&Path>::new());
    let mut held = record.files().count();
    for (index, path) in paths.iter().enumerate() {
        if !ShelfRecord::holds(path) {
            taken.refused += 1;
        } else if going.iter().any(|other| super::record::same_path(other, path)) {
            // Named twice in one go.
        } else if record.has(path) {
            going.push(path);
        } else if held >= MOST_SHELF_FILES {
            taken.over = paths.len() - index;
            break;
        } else {
            held += 1;
            going.push(path);
        }
    }
    // The last one put is the first one shown.
    for path in going.iter().rev() {
        record.put(path, now);
    }
    taken.kept = going.len();
    taken
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MOST_SHELF_FILES, ShelfChange, Taken};
    use crate::config::shelf::ShelfRecord;
    use std::path::PathBuf;

    const NOON: i64 = 1_794_560_400;

    fn put(names: &[&str]) -> ShelfChange {
        ShelfChange::Put { paths: names.iter().map(|name| PathBuf::from(format!(r"C:\s\{name}"))).collect(), now: NOON }
    }

    fn names(record: &ShelfRecord) -> Vec<String> {
        record.files().map(|file| file.path.file_name().expect("a name").to_string_lossy().into_owned()).collect()
    }

    #[test]
    fn what_comes_together_keeps_its_order_and_what_is_there_moves_to_the_front() {
        let mut record = ShelfRecord::default();
        assert_eq!(put(&["a", "b", "c"]).apply(&mut record), Taken { kept: 3, ..Taken::default() });
        assert_eq!(names(&record), ["a", "b", "c"]);
        assert_eq!(put(&["d", "C", "d"]).apply(&mut record), Taken { kept: 2, ..Taken::default() });
        assert_eq!(names(&record), ["d", "C", "a", "b"], "none is there twice");
    }

    #[test]
    fn a_full_shelf_takes_no_more_and_still_moves_what_it_has() {
        let mut record = ShelfRecord::default();
        let all: Vec<String> = (0..MOST_SHELF_FILES - 1).map(|number| format!("{number}")).collect();
        put(&all.iter().map(String::as_str).collect::<Vec<_>>()).apply(&mut record);
        assert_eq!(put(&["5", "x", "5", "y", "z", "6"]).apply(&mut record), Taken { kept: 2, over: 3, refused: 0 }, "all from the first turned away");
        assert_eq!(record.files().count(), MOST_SHELF_FILES);
        assert_eq!(names(&record)[..3], ["5", "x", "0"], "nothing that was there went for it");
    }

    #[test]
    fn a_path_that_is_not_whole_is_refused_and_the_others_are_taken() {
        let mut record = ShelfRecord::default();
        let paths = vec![PathBuf::from("a.txt"), PathBuf::from(r"C:\a.txt"), PathBuf::from("C:\\a\nb")];
        assert_eq!(ShelfChange::Put { paths, now: NOON }.apply(&mut record), Taken { kept: 1, over: 0, refused: 2 });
    }

    #[test]
    fn an_undo_brings_back_what_a_removal_and_a_clearing_took_in_its_place() {
        let mut record = ShelfRecord::default();
        put(&["a", "b", "c"]).apply(&mut record);
        let before = record.clone();
        for taken in [&["b"][..], &["a", "c"], &["c", "b", "a"]] {
            let paths: Vec<PathBuf> = taken.iter().map(|name| PathBuf::from(format!(r"C:\s\{name}"))).collect();
            let links = record.links_to(&paths);
            ShelfChange::Remove(paths).apply(&mut record);
            assert_eq!(record.files().count(), 3 - taken.len());
            ShelfChange::PutBack(links).apply(&mut record);
            assert_eq!(record, before);
        }
    }

    #[test]
    fn a_list_longer_than_the_shelf_holds_is_kept_and_takes_no_more() {
        let sections = (0..MOST_SHELF_FILES + 3).map(|number| format!("[item.{number}]\nkind = file\npath = C:\\s\\{number}\n"));
        let text = crate::config::decode::decode(sections.collect::<String>().as_bytes()).expect("text");
        let (mut record, whole) = ShelfRecord::read(&text);
        assert_eq!((record.files().count(), whole), (MOST_SHELF_FILES + 3, true));
        assert_eq!(put(&["7", "new"]).apply(&mut record), Taken { kept: 1, over: 1, refused: 0 });
        assert_eq!((record.files().count(), names(&record)[0].as_str()), (MOST_SHELF_FILES + 3, "7"));
    }
}
