//! What the jump lists worker keeps of each app's own file: what it read,
//! under the file's stamp (its time and size). A read stands while the file
//! keeps that stamp, the file framed or refused alike, since reading it again
//! would come to the same; a file that is gone, or that could not be read
//! whole (a lock, a scan, a sharing violation), keeps nothing, so the next
//! ask reads it again. At most 64 apps are kept.

// -- Std Imports --
use std::collections::HashMap;

/// The most apps whose file is kept.
const MOST_KEPT: usize = 64;

/// How a read of an app's own file went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileRead<Stamp> {
    /// No file.
    Absent,
    /// Read whole, as it stood at `Stamp`.
    Whole(Stamp),
    /// It could not be read whole.
    Unread,
}

/// Each app's last read of its own file, by its ID in lower case.
pub struct KeptFiles<Stamp, Read> {
    files: HashMap<String, (Stamp, Read)>,
}

impl<Stamp, Read> Default for KeptFiles<Stamp, Read> {
    fn default() -> Self {
        KeptFiles { files: HashMap::new() }
    }
}

impl<Stamp: PartialEq + Copy, Read: Clone> KeptFiles<Stamp, Read> {
    /// What was read of `id`'s file while it still has the stamp `now`.
    pub fn kept(&self, id: &str, now: Option<Stamp>) -> Option<Read> {
        let (stamp, read) = self.files.get(&id.to_lowercase())?;
        (Some(*stamp) == now).then(|| read.clone())
    }

    /// Note a read of `id`'s file that went as `outcome`, giving `read`.
    pub fn note(&mut self, id: &str, outcome: FileRead<Stamp>, read: Read) {
        let key = id.to_lowercase();
        match outcome {
            FileRead::Whole(stamp) => {
                if self.files.len() >= MOST_KEPT && !self.files.contains_key(&key) {
                    self.files.clear();
                }
                self.files.insert(key, (stamp, read));
            }
            FileRead::Absent | FileRead::Unread => {
                self.files.remove(&key);
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FileRead, KeptFiles};

    #[test]
    fn a_read_stands_while_the_file_keeps_its_stamp_and_one_not_read_whole_is_read_again() {
        let mut kept: KeptFiles<u32, &str> = KeptFiles::default();
        kept.note("App", FileRead::Whole(7), "tasks");
        assert_eq!(kept.kept("app", Some(7)), Some("tasks"), "the same file");
        assert_eq!(kept.kept("app", Some(8)), None, "written since");
        assert_eq!(kept.kept("app", None), None, "gone since");
        kept.note("app", FileRead::Unread, "");
        assert_eq!(kept.kept("app", Some(7)), None, "a read that failed keeps nothing, so the next ask reads again");
        kept.note("app", FileRead::Whole(9), "refused");
        assert_eq!(kept.kept("APP", Some(9)), Some("refused"), "a file refused whole stands under its stamp");
        kept.note("app", FileRead::Absent, "");
        assert_eq!(kept.kept("app", Some(9)), None);
    }

    #[test]
    fn at_most_64_apps_are_kept() {
        let mut kept: KeptFiles<u32, u32> = KeptFiles::default();
        for index in 0..64 {
            kept.note(&format!("app{index}"), FileRead::Whole(1), index);
        }
        kept.note("app0", FileRead::Whole(2), 99);
        assert_eq!(kept.kept("app1", Some(1)), Some(1), "a known app read again keeps the rest");
        kept.note("newcomer", FileRead::Whole(1), 7);
        assert_eq!((kept.kept("app1", Some(1)), kept.kept("newcomer", Some(1))), (None, Some(7)));
    }
}
