//! What an import's preview says of glass: the file comes from someone else,
//! and one key of it, or a preset it chooses, changes how all of Hexway looks.

// -- Crate Imports --
use super::super::live_settings::resolve_live;
use crate::config::{ConfigFile, ImportPlan, SettingsStore};
use crate::locale::Catalog;
use crate::ui::settings_copy as copy;

/// The line saying `plan` turns glass on over `store` under `config`; `None`
/// while the look is glass already, or `config` keeps it off.
pub(super) fn glass_line(plan: &ImportPlan, store: &SettingsStore, config: &ConfigFile, catalog: &Catalog) -> Option<String> {
    let is_glass = |store: &SettingsStore| resolve_live(config, store, &[], None, (true, false, false)).settings.look.glass.is_on();
    let (after, _) = store.with_operations(&plan.operations).ok()?;
    (is_glass(&after) && !is_glass(store)).then(|| catalog.text(copy::IMPORT_TURNS_GLASS_ON).to_owned())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::glass_line;
    use crate::config::{
        BundlePart, ConfigFile, ImportContext, ImportMode, SystemIdSource, export_bundle, import_bundle, reload_config_file, store_from_text,
    };
    use crate::locale::Catalog;
    use crate::ui::settings_copy as copy;

    /// What the preview says of `theirs` brought over `mine` under `config`.
    fn said(theirs: &str, mine: &str, config: &ConfigFile) -> Option<String> {
        let text = export_bundle(&store_from_text(theirs), &[BundlePart::Look], &[], None, "2026-01-01").text;
        let mine = store_from_text(mine);
        let context = ImportContext { source: &mut SystemIdSource::new(), held_ids: &[], chords: &[], mode: ImportMode::AddPages, healed: None };
        let plan = import_bundle(&mine, text.as_bytes(), context).expect("a plan");
        glass_line(&plan, &mine, config, Catalog::english())
    }

    #[test]
    fn a_file_that_turns_glass_on_says_so_by_its_key_or_by_its_preset() {
        let line = Some(Catalog::english().text(copy::IMPORT_TURNS_GLASS_ON).to_owned());
        let preset = "[look]\npreset = preset.0a1b2c3d\n\n[preset.0a1b2c3d]\nname = Cobalt\nstyle = glass\n";
        let free = ConfigFile::default();
        assert_eq!(said("[look]\nstyle = glass\n", "", &free), line);
        assert_eq!(said(preset, "", &free), line);
        assert_eq!(said("[look]\nmaterial = lens\n", "", &free), None, "a material alone changes nothing seen");
        assert_eq!(said("[look]\nstyle = glass\nmaterial = lens\n", "[look]\nstyle = glass\n", &free), None, "it is on already");
        let locked = reload_config_file(Some(b"[look]\nstyle = standard\n")).expect("the file reads");
        assert_eq!(said("[look]\nstyle = glass\n", "", &locked), None, "config.ini keeps it off");
    }
}
