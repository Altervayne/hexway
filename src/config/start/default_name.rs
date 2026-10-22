//! The names Hexway words itself, for a tile, a folder or a routine with no
//! name of its own: kept as what they are, never as words, so they show in the
//! language active when drawn and never reach a file. An edit names what it
//! changed the same way.

/// What a worded name counts for in a history step's size: no less than the
/// longest of them in English.
const WORDED_WEIGHT: usize = 16;

/// A name Hexway words itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DefaultName {
    /// A Hexway action's own name, by its `builtin:` token.
    Builtin(String),
    /// The first-run seed's Files and Settings tiles, before they are written,
    /// and a bare `[launcher]`'s Files with no label of its own.
    SeedFiles,
    SeedSettings,
    /// A routine with no `name` of its own.
    UnnamedRoutine,
    /// A folder with no `name` of its own.
    UnnamedFolder,
    /// A tile whose target cannot be read, or names something gone.
    Unavailable,
    /// A label with no text.
    Divider,
    /// A tab with no `name` of its own, by its place among its panel's tabs,
    /// from 1.
    UnnamedTab(usize),
}

/// An item as an edit names it: its own name, or one Hexway words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemName {
    Own(String),
    Default(DefaultName),
}

impl ItemName {
    /// The name shown as `label`, or the default it stands for.
    pub(in crate::config) fn of(label: &str, default: Option<&DefaultName>) -> ItemName {
        match default {
            Some(default) => ItemName::Default(default.clone()),
            None => ItemName::Own(label.to_owned()),
        }
    }

    /// Its length in a history step's weight.
    pub(in crate::config) fn weight(&self) -> usize {
        match self {
            ItemName::Own(name) => name.len(),
            ItemName::Default(_) => WORDED_WEIGHT,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
impl DefaultName {
    /// The name in English, from the catalog, as the tests read a layout by
    /// its names.
    pub(crate) fn test_word(&self) -> String {
        let key = match self {
            DefaultName::Builtin(token) => format!("builtin.{token}"),
            DefaultName::SeedFiles => "name.seed_files".to_owned(),
            DefaultName::SeedSettings => "name.seed_settings".to_owned(),
            DefaultName::UnnamedRoutine => "name.unnamed_routine".to_owned(),
            DefaultName::UnnamedFolder => "name.unnamed_folder".to_owned(),
            DefaultName::Unavailable => "name.unavailable".to_owned(),
            DefaultName::Divider => "name.divider".to_owned(),
            DefaultName::UnnamedTab(number) => {
                return crate::locale::Catalog::english().fill_named("name.unnamed_tab", &[("number", &number.to_string())]);
            }
        };
        crate::locale::Catalog::english().fill_named(&key, &[])
    }
}

#[cfg(test)]
impl crate::config::StartTile {
    /// The tile's name as shown in English: its own, or the one Hexway words.
    pub(crate) fn test_name(&self) -> String {
        match &self.default_name {
            Some(default) if self.label.is_empty() => default.test_word(),
            _ => self.label.clone(),
        }
    }
}

/// A folder's name as shown in English, for the tests.
#[cfg(test)]
pub(crate) fn test_folder_name(name: &str) -> String {
    if name.is_empty() {
        DefaultName::UnnamedFolder.test_word()
    } else {
        name.to_owned()
    }
}
