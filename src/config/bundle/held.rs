//! What the person already has, as an import tells it from what a file brings:
//! compared as healing leaves both. Until the installed apps are known nothing
//! heals, so a program is also the app a record already heals it to, by the
//! program that record falls back to. A program several apps fall back to, as
//! a browser's web apps do, says nothing of which one a record opens.

// -- Std Imports --
use std::collections::{HashMap, HashSet};

// -- Crate Imports --
use super::import::Healed;
use crate::config::ini::IniDocument;
use crate::config::start::TileTarget;

/// The apps that fall back to each program, in lower case.
pub(super) struct AppPrograms(HashMap<String, HashSet<String>>);

impl AppPrograms {
    /// Those of the file being imported.
    pub(super) fn of(document: &IniDocument) -> AppPrograms {
        let mut programs = AppPrograms(HashMap::new());
        for section in document.sections() {
            let value = |key: &str| section.entry(key).map(|entry| entry.value.trim());
            if let Some(Ok(target)) = value("target").map(TileTarget::parse) {
                programs.add(&target, value("target_path"));
            }
        }
        programs
    }

    pub(super) fn add(&mut self, target: &TileTarget, target_path: Option<&str>) {
        if let (TileTarget::App(app), Some(program)) = (target, target_path) {
            self.0.entry(program.to_ascii_lowercase()).or_default().insert(app.to_ascii_lowercase());
        }
    }

    /// Whether several apps fall back to `program`.
    pub(super) fn is_shared(&self, program: &str) -> bool {
        self.0.get(&program.to_ascii_lowercase()).is_some_and(|apps| apps.len() > 1)
    }
}

/// The targets of the person's records, in lower case.
pub(super) struct Held<'a> {
    healed: Option<Healed<'a>>,
    opened: HashSet<String>,
    /// The programs its apps fall back to.
    programs: HashSet<String>,
    /// The person's apps and the file's, by program.
    apps: AppPrograms,
}

impl<'a> Held<'a> {
    pub(super) fn new(healed: Option<Healed<'a>>, document: &IniDocument) -> Held<'a> {
        Held { healed, opened: HashSet::new(), programs: HashSet::new(), apps: AppPrograms::of(document) }
    }

    pub(super) fn add(&mut self, target: &TileTarget, target_path: Option<&str>) {
        self.opened.insert(self.key(target));
        self.apps.add(target, target_path);
        if let (TileTarget::App(_), Some(program)) = (target, target_path) {
            self.programs.insert(program.to_ascii_lowercase());
        }
    }

    /// Whether a record of the person's opens what `target` does.
    pub(super) fn has(&self, target: &TileTarget, target_path: Option<&str>) -> bool {
        if self.opened.contains(&self.key(target)) {
            return true;
        }
        if self.healed.is_some() {
            return false;
        }
        match (target, target_path) {
            (TileTarget::Path(program), _) => self.programs.contains(&program.to_ascii_lowercase()),
            (TileTarget::App(_), Some(program)) => {
                !self.apps.is_shared(program) && self.opened.contains(&self.key(&TileTarget::Path(program.to_owned())))
            }
            _ => false,
        }
    }

    /// `target` as a record opening it is once healed.
    fn key(&self, target: &TileTarget) -> String {
        let app = match (target, self.healed) {
            (TileTarget::Path(program), Some(healed)) => healed(program).map(|(app, _)| app),
            _ => None,
        };
        app.as_ref().unwrap_or(target).to_text().to_ascii_lowercase()
    }
}
