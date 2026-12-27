//! The modules as one small value: each module by name, and the set an
//! install record lists. A module is added when the record has its section,
//! whether it is a program of its own or part of Hexway's.

// -- Crate Imports --
use super::{InstallRecord, MODULE_PROGRAMS};

/// A module the person can add, in the order Setup shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Module {
    /// The colour picker.
    Hexpick,
    /// Screenshots, screen recordings and text from the screen.
    Hexsnap,
    /// The screen ruler.
    Hexspan,
    /// The clipboard history.
    Hexboard,
}

impl Module {
    /// Its name, the same in every language.
    pub fn name(self) -> &'static str {
        MODULE_PROGRAMS.iter().find(|program| program.module == self).map_or("", |program| program.name)
    }
}

/// Some of the modules, one bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModuleSet(u8);

impl ModuleSet {
    pub const NONE: ModuleSet = ModuleSet(0);
    pub const ALL: ModuleSet =
        ModuleSet::NONE.with(Module::Hexpick).with(Module::Hexsnap).with(Module::Hexspan).with(Module::Hexboard);

    /// The modules whose captures the modules' history keeps.
    pub const WITH_HISTORY: ModuleSet = ModuleSet::NONE.with(Module::Hexpick).with(Module::Hexsnap).with(Module::Hexspan);

    /// This set and `module`.
    pub const fn with(self, module: Module) -> ModuleSet {
        ModuleSet(self.0 | 1 << module as u8)
    }

    /// This set and every module of `other`.
    pub const fn and(self, other: ModuleSet) -> ModuleSet {
        ModuleSet(self.0 | other.0)
    }

    /// This set but `module`.
    pub const fn without(self, module: Module) -> ModuleSet {
        ModuleSet(self.0 & !(1 << module as u8))
    }

    /// Every module but these.
    pub const fn others(self) -> ModuleSet {
        ModuleSet(ModuleSet::ALL.0 & !self.0)
    }

    /// This set but every module of `other`.
    pub const fn without_all(self, other: ModuleSet) -> ModuleSet {
        ModuleSet(self.0 & !other.0)
    }

    pub const fn has(self, module: Module) -> bool {
        self.0 & 1 << module as u8 != 0
    }

    /// Whether it holds any module `other` does.
    pub const fn shares(self, other: ModuleSet) -> bool {
        self.0 & other.0 != 0
    }

    /// The modules `record` lists.
    pub fn of(record: &InstallRecord) -> ModuleSet {
        let listed = MODULE_PROGRAMS.iter().filter(|program| record.lists(program));
        listed.fold(ModuleSet::NONE, |set, program| set.with(program.module))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Module, ModuleSet};
    use crate::config::install_record::{InstallRecord, MODULE_PROGRAMS, ProgramRecord};

    fn record(tokens: &[&str]) -> InstallRecord {
        let program = |token: &&str| ProgramRecord { token: (*token).to_owned(), ..ProgramRecord::default() };
        InstallRecord { programs: tokens.iter().map(program).collect(), ..InstallRecord::default() }
    }

    #[test]
    fn a_record_gives_exactly_the_modules_it_lists() {
        assert_eq!(ModuleSet::of(&record(&["hexway"])), ModuleSet::NONE, "Hexway alone, and no module");
        let some = ModuleSet::of(&record(&["hexway", "hexsnap", "hexboard", "hexlens"]));
        assert!(some.has(Module::Hexsnap) && some.has(Module::Hexboard));
        assert!(!some.has(Module::Hexpick) && !some.has(Module::Hexspan));
        assert_eq!(some, ModuleSet::NONE.with(Module::Hexsnap).with(Module::Hexboard), "an unknown token adds nothing");
        assert_eq!(ModuleSet::of(&record(&["hexpick", "hexsnap", "hexspan", "hexboard"])), ModuleSet::ALL);
    }

    #[test]
    fn each_module_setup_knows_is_one_of_the_set_under_its_own_token() {
        for program in MODULE_PROGRAMS {
            let alone = ModuleSet::of(&record(&[program.token]));
            assert_eq!(alone, ModuleSet::NONE.with(program.module), "{}", program.token);
            assert_eq!((format!("{:?}", program.module).as_str(), program.module.name()), (program.name, program.name));
            assert_eq!(ModuleSet::WITH_HISTORY.shares(alone), program.module != Module::Hexboard, "{}", program.token);
            assert!(ModuleSet::ALL.has(program.module) && !ModuleSet::NONE.has(program.module));
        }
    }
}
