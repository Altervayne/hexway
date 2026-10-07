//! One parsed section and its entries: the shape the reader hands to the
//! mapping and the stores. The reader assembles them in `ini`.

/// One `[name]` section and its entries. The name is the trimmed text between
/// the brackets in the person's own spelling, so a monitor device name keeps its
/// backslashes and a launcher label keeps its case.
pub(super) struct IniSection {
    pub(super) name: String,
    pub(super) line_number: usize,
    entries: Vec<IniEntry>,
    /// Keys written more than once, lower case. Only the first copy is an
    /// entry; a record that runs something checks this, since it cannot tell
    /// which copy was meant.
    repeated_keys: Vec<String>,
}

impl IniSection {
    pub(super) fn new(name: String, line_number: usize) -> IniSection {
        IniSection {
            name,
            line_number,
            entries: Vec::new(),
            repeated_keys: Vec::new(),
        }
    }

    /// The entry for a key, ignoring ASCII case. A repeated key never enters the
    /// section, so there is at most one match.
    pub(super) fn entry(&self, key: &str) -> Option<&IniEntry> {
        self.entries
            .iter()
            .find(|entry| entry.key.eq_ignore_ascii_case(key))
    }

    /// Every entry, in file order.
    pub(super) fn entries(&self) -> &[IniEntry] {
        &self.entries
    }

    /// The keys written more than once, lower case, in the order found.
    pub(super) fn repeated_keys(&self) -> &[String] {
        &self.repeated_keys
    }

    /// Add the first copy of a key.
    pub(super) fn push_entry(&mut self, entry: IniEntry) {
        self.entries.push(entry);
    }

    /// Note a key written again after its first copy.
    pub(super) fn note_repeated_key(&mut self, key: &str) {
        let lower = key.to_ascii_lowercase();
        if !self.repeated_keys.contains(&lower) {
            self.repeated_keys.push(lower);
        }
    }
}

/// One `key = value` line, both trimmed, with its line number so the mapping can
/// cite a bad value.
pub(super) struct IniEntry {
    pub(super) key: String,
    pub(super) value: String,
    pub(super) line_number: usize,
}
