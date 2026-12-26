//! A folder for Hexway checked on this PC: when it is picked, with no side
//! effect, and again when the run begins, on the worker, before anything is
//! written. A share is told apart by its name and its drive's kind before
//! any file in it is touched. At the start of a run the folder is made, one
//! level and never its parents, locked to this account when it is outside
//! the person's profile; then a probe writes a file and a second name of it
//! and takes both away, which proves the account may write there and the
//! drive keeps the second name an update swaps through.

// -- Std Imports --
use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

// -- Crate Imports --
use super::folder_rules::{FolderPlaces, is_drive_root, is_too_long, place_refusal, program_folders, safety_refusal};
use super::setup_report::SetupReport;
use crate::app::install_folder::{PROBE_NAMES, resolved_folder, resolved_plan, same_path_text, trusted_record};
use crate::app::uninstall::is_link;
use crate::config::MODULE_PROGRAMS;
use crate::platform::{
    DriveKind, KnownPlace, create_private_folder, data_folders, data_folders_of, drive_kind,
    installed_program_locations, is_private_folder, known_place,
};
use crate::ui::FolderRefusal;

/// What a folder that passed is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CheckedFolder {
    /// As the file system resolves it, without its verbatim prefix.
    pub(super) folder: PathBuf,
    /// It holds an install whose record names it.
    pub(super) installed: bool,
}

/// `path` resolved when it is on a fixed drive; a place redirected to a
/// share, or on a drive not there, is kept as written and never touched.
pub(super) fn resolved_if_local(path: PathBuf) -> PathBuf {
    if drive_kind(&path.to_string_lossy()) != DriveKind::Fixed {
        return path;
    }
    resolved_folder(&path).unwrap_or(path)
}

/// The places a folder is weighed against on this PC, resolved.
pub(super) fn places_now() -> FolderPlaces {
    let place = |place| known_place(place).map(resolved_if_local);
    let places = |list: &[KnownPlace]| list.iter().filter_map(|known| place(*known)).collect::<Vec<_>>();
    let profile = place(KnownPlace::Profile);
    let mut onedrive = places(&[KnownPlace::OneDrive]);
    // A business OneDrive is a folder of its own in the profile, named after
    // the organisation: "OneDrive - Name".
    let local_profile = profile.as_deref().filter(|profile| drive_kind(&profile.to_string_lossy()) == DriveKind::Fixed);
    if let Some(entries) = local_profile.and_then(|profile| std::fs::read_dir(profile).ok()) {
        let named = |name: &str| name.to_ascii_lowercase().starts_with("onedrive");
        onedrive.extend(entries.flatten().filter(|entry| named(&entry.file_name().to_string_lossy())).map(|entry| entry.path()));
    }
    let personal = places(&[KnownPlace::Profile, KnownPlace::Desktop, KnownPlace::Documents, KnownPlace::Downloads]);
    let anchors: Vec<PathBuf> =
        personal.iter().chain(&places(&[KnownPlace::LocalAppData, KnownPlace::UserProgramFiles])).cloned().collect();
    let locations = installed_program_locations().into_iter().map(|location| resolved_if_local(PathBuf::from(location)));
    FolderPlaces {
        administrator: places(&[KnownPlace::Windows, KnownPlace::ProgramFiles, KnownPlace::ProgramFilesX86]),
        shared: places(&[KnownPlace::ProgramData, KnownPlace::Public]),
        // Hexway's data folders and each module's, which Hexway writes too.
        settings: data_folders()
            .into_iter()
            .chain(MODULE_PROGRAMS.iter().flat_map(|module| data_folders_of(module.data_folder)))
            .flatten()
            .map(resolved_if_local)
            .collect(),
        roams: places(&[KnownPlace::RoamingAppData]),
        low_rights: places(&[KnownPlace::LocalAppDataLow]),
        temp: vec![resolved_if_local(std::env::temp_dir())],
        onedrive,
        personal,
        profiles: place(KnownPlace::UserProfiles),
        profile,
        programs: program_folders(locations.collect(), &anchors),
    }
}

/// Check `folder`, the one Hexway would go in, against `places`, with no
/// side effect: the first reason it cannot hold Hexway, or what it is. A
/// folder holding this account's install is weighed by the rules that keep
/// it safe alone (its drive, a link, the places that need administrator
/// rights), never by the rules that keep a new install out of someone's
/// way. A folder this run made, or one a run that died made with Setup's own
/// access list, is no longer someone else's empty folder.
pub(super) fn check_folder(folder: &Path, places: &FolderPlaces, made_here: bool) -> Result<CheckedFolder, FolderRefusal> {
    // A name that does not survive the record, or that a link could read as
    // a variable.
    let Some(text) = folder.to_str().filter(|text| !text.contains('%')) else {
        return Err(FolderRefusal::BadName);
    };
    drive_refusal(text)?;
    let resolved = resolved_plan(folder).ok_or(FolderRefusal::CannotReach)?;
    drive_refusal(&resolved.to_string_lossy())?;
    if is_drive_root(&resolved) {
        return Err(FolderRefusal::NotEmpty);
    }
    let metadata = std::fs::symlink_metadata(&resolved).ok();
    let installed = metadata.as_ref().is_some_and(|metadata| metadata.is_dir()) && trusted_record(&resolved).is_some();
    if let Some(refusal) = if installed { safety_refusal(&resolved, places) } else { place_refusal(&resolved, places) } {
        return Err(refusal);
    }
    match &metadata {
        Some(metadata) if !metadata.is_dir() => return Err(FolderRefusal::NotEmpty),
        Some(_) if installed => {}
        Some(_) if !is_empty(&resolved) => return Err(FolderRefusal::NotEmpty),
        // Outside the profile, a folder already there keeps the access list
        // it was made with, which may let other accounts in.
        Some(_) if !made_here && !in_profile(&resolved, places) && !is_private_folder(&resolved) => {
            return Err(FolderRefusal::MadeElsewhere);
        }
        _ => {}
    }
    let linked = [Some(folder), folder.parent()]
        .into_iter()
        .flatten()
        .any(|path| std::fs::symlink_metadata(path).is_ok_and(|metadata| is_link(&metadata)));
    if linked {
        return Err(FolderRefusal::Link);
    }
    if !installed && is_too_long(&resolved) {
        return Err(FolderRefusal::TooLong);
    }
    Ok(CheckedFolder { folder: resolved, installed })
}

/// The refusal a drive's kind gives, decided from the path alone.
fn drive_refusal(path: &str) -> Result<(), FolderRefusal> {
    match drive_kind(path) {
        DriveKind::Fixed => Ok(()),
        DriveKind::Network => Err(FolderRefusal::Network),
        DriveKind::Missing | DriveKind::Other => Err(FolderRefusal::Removable),
    }
}

fn is_empty(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_none())
}

fn in_profile(folder: &Path, places: &FolderPlaces) -> bool {
    places.profile.as_deref().is_some_and(|profile| super::folder_rules::is_within(folder, profile))
}

/// Make `folder`, as resolved when it was chosen, ready for the run: checked
/// again, made when it is not there, then probed. Its parent is made only
/// for Setup's own default folder (`default`), inside Windows' per-user
/// programs folder, which a new account may not have yet. Returns whether
/// this call made the folder; a refusal takes away what this call made.
/// What Windows said of a folder it would not make goes in `report`.
pub(super) fn prepare_folder(
    folder: &Path,
    places: &FolderPlaces,
    (made_here, default): (bool, bool),
    report: &SetupReport,
) -> Result<bool, FolderRefusal> {
    prepare_folder_with(folder, places, (made_here, default), probe, report)
}

/// `prepare_folder`, with the probe given.
fn prepare_folder_with(
    folder: &Path,
    places: &FolderPlaces,
    (made_here, default): (bool, bool),
    probe: impl Fn(&Path) -> Result<(), FolderRefusal>,
    report: &SetupReport,
) -> Result<bool, FolderRefusal> {
    let checked = check_folder(folder, places, made_here)?;
    // The record, the Installed apps entry and the shortcuts name the folder
    // as it was resolved when chosen: one that resolves elsewhere now moved.
    if !same_path_text(&checked.folder, folder) {
        return Err(FolderRefusal::Link);
    }
    let made = !checked.folder.exists();
    if made && default {
        if let Some(parent) = checked.folder.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    if made {
        let created = if in_profile(&checked.folder, places) {
            std::fs::create_dir(&checked.folder).map_err(|error| error.to_string())
        } else {
            create_private_folder(&checked.folder)
        };
        if let Err(error) = created {
            report.note(format!("hexway: the install folder {} could not be made: {error}", checked.folder.display()));
            return Err(FolderRefusal::NotWritable);
        }
    }
    let unmade = |refusal| {
        if made {
            let _ = std::fs::remove_dir(&checked.folder);
        }
        refusal
    };
    // Made, it must still be the plain folder that was checked.
    let still = std::fs::symlink_metadata(&checked.folder).is_ok_and(|metadata| !is_link(&metadata))
        && resolved_folder(&checked.folder).is_some_and(|now| same_path_text(&now, &checked.folder));
    if !still {
        return Err(unmade(FolderRefusal::Link));
    }
    probe(&checked.folder).map_err(unmade)?;
    Ok(made)
}

/// Write a file in `folder`, give it a second name, and take both away.
pub(super) fn probe(folder: &Path) -> Result<(), FolderRefusal> {
    let [file, link] = PROBE_NAMES.map(|name| folder.join(name));
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_file(&file);
    if OpenOptions::new().write(true).create_new(true).open(&file).is_err() {
        return Err(FolderRefusal::NotWritable);
    }
    let linked = std::fs::hard_link(&file, &link);
    let _ = std::fs::remove_file(&link);
    let _ = std::fs::remove_file(&file);
    linked.map_err(|_| FolderRefusal::HardLinks)
}

/// Take away what a probe of `folder` left when its run died between its
/// writes; never through a link.
pub(super) fn clear_probe(folder: &Path) {
    if std::fs::symlink_metadata(folder).is_ok_and(|metadata| !is_link(&metadata)) {
        for name in PROBE_NAMES {
            let _ = std::fs::remove_file(folder.join(name));
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{check_folder, prepare_folder, prepare_folder_with, probe};
    use crate::app::install_folder::resolved_folder;
    use crate::app::installer::folder_rules::FolderPlaces;
    use crate::app::installer::setup_report::{REPORT_FILE_NAME, SetupReport};
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::platform::create_private_folder;
    use crate::ui::FolderRefusal;
    use std::path::Path;

    #[test]
    fn every_module_s_data_folders_count_as_settings_a_folder_is_refused_under() {
        // Only the known folders' paths are read; nothing is made or written.
        let settings = super::places_now().settings;
        for product in ["Hexway", "Hexpick", "Hexsnap", "Hexspan", "Hexboard"] {
            let found = settings.iter().filter(|folder| folder.ends_with(product)).count();
            assert_eq!(found, 2, "{product}: its local and its roaming folder");
        }
    }

    /// Places with the scratch folder inside the profile, and nothing that
    /// would refuse it: the scratch folders live under the temp folder.
    fn places(scratch: &ScratchFolder) -> FolderPlaces {
        FolderPlaces { profile: resolved_folder(&scratch.path), ..FolderPlaces::default() }
    }

    #[test]
    fn a_new_or_empty_folder_passes_and_one_with_files_or_a_link_does_not() {
        let scratch = ScratchFolder::new("folder_checks");
        let places = places(&scratch);
        let fresh = scratch.path.join("Apps").join("Hexway");
        std::fs::create_dir_all(fresh.parent().expect("parent")).expect("scratch");
        let checked = check_folder(&fresh, &places, false).expect("a folder to make");
        assert!(!checked.installed && !checked.folder.to_string_lossy().starts_with(r"\\?\"));
        std::fs::create_dir_all(&fresh).expect("scratch");
        assert!(check_folder(&fresh, &places, false).is_ok(), "empty, in the profile");
        std::fs::write(fresh.join("notes.txt"), b"mine").expect("scratch");
        assert_eq!(check_folder(&fresh, &places, false), Err(FolderRefusal::NotEmpty));
        let outside = FolderPlaces::default();
        let empty = scratch.path.join("Empty");
        std::fs::create_dir_all(&empty).expect("scratch");
        assert_eq!(check_folder(&empty, &outside, false), Err(FolderRefusal::MadeElsewhere), "someone else's folder");
        assert!(check_folder(&empty, &outside, true).is_ok(), "the one this run made");
        let private = scratch.path.join("Private");
        create_private_folder(&private).expect("made as Setup makes it");
        assert!(check_folder(&private, &outside, false).is_ok(), "one a run that died made");
        let linked = scratch.path.join("Linked");
        scratch.junction(&linked, &empty);
        assert_eq!(check_folder(&linked, &places, false), Err(FolderRefusal::Link));
        assert_eq!(check_folder(&scratch.path.join("100%").join("Hexway"), &places, false), Err(FolderRefusal::BadName));
        assert_eq!(check_folder(Path::new(r"\\server\share\Hexway"), &places, false), Err(FolderRefusal::Network));
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
        assert_eq!(check_folder(Path::new(&format!(r"{system}\")), &places, false), Err(FolderRefusal::NotEmpty), "a root");
    }

    #[test]
    fn an_install_is_weighed_by_the_safety_rules_alone() {
        let scratch = ScratchFolder::new("folder_checks_install");
        let apps = resolved_folder(&scratch.path).expect("scratch").join("Apps");
        let install = apps.join("Hexway");
        std::fs::create_dir_all(&install).expect("scratch");
        let record = format!("[install]\r\nfolder = {}\r\nversion = 1.0.0\r\n", install.display());
        std::fs::write(install.join("install.ini"), record).expect("record");
        let places = FolderPlaces { programs: vec![apps.clone()], personal: vec![apps.clone()], ..FolderPlaces::default() };
        let checked = check_folder(&install, &places, false).expect("still the install");
        assert!(checked.installed, "another program's folder, an own-files folder, outside the profile: all beside the point");
        let administrator = FolderPlaces { administrator: vec![apps.clone()], ..FolderPlaces::default() };
        assert_eq!(check_folder(&install, &administrator, false), Err(FolderRefusal::Administrator));
        let empty = apps.join("Other").join("Hexway");
        std::fs::create_dir_all(&empty).expect("scratch");
        assert_eq!(check_folder(&empty, &places, false), Err(FolderRefusal::OtherProgram), "a new install keeps out");
    }

    #[test]
    fn preparing_makes_one_level_probes_and_leaves_nothing_behind() {
        let scratch = ScratchFolder::new("folder_prepare");
        let places = places(&scratch);
        let base = resolved_folder(&scratch.path).expect("scratch");
        let report = SetupReport::new(&base, "hexway: Setup".to_owned());
        let folder = base.join("Hexway");
        assert_eq!(prepare_folder(&folder, &places, (false, false), &report), Ok(true));
        assert!(folder.is_dir());
        assert_eq!(std::fs::read_dir(&folder).expect("listed").count(), 0, "the probe took its files away");
        assert_eq!(prepare_folder(&folder, &places, (true, false), &report), Ok(false), "made already");
        let deeper = base.join("Missing").join("Hexway");
        assert!(prepare_folder(&deeper, &places, (false, false), &report).is_err(), "never its parents");
        assert!(!base.join("Missing").exists());
        let said = std::fs::read_to_string(base.join(REPORT_FILE_NAME)).expect("the report");
        let line = format!("hexway: the install folder {} could not be made: ", deeper.display());
        assert!(said.contains(&line) && said.contains("os error"), "what Windows said goes in the report: {said}");
        let default = base.join("Programs").join("Hexway");
        assert_eq!(prepare_folder(&default, &places, (false, true), &report), Ok(true), "the default folder's parent is made");
        assert_eq!(probe(&folder), Ok(()));
        assert_eq!(probe(&base.join("Gone")), Err(FolderRefusal::NotWritable));
    }

    #[test]
    fn a_probe_that_fails_takes_away_the_folder_it_was_made_for() {
        let scratch = ScratchFolder::new("folder_probe");
        let places = places(&scratch);
        let base = resolved_folder(&scratch.path).expect("scratch");
        let folder = base.join("Hexway");
        let report = SetupReport::new(&base, "hexway: Setup".to_owned());
        let refused = prepare_folder_with(&folder, &places, (false, false), |_| Err(FolderRefusal::HardLinks), &report);
        assert_eq!(refused, Err(FolderRefusal::HardLinks));
        assert!(!folder.exists(), "the folder this call made goes");
        std::fs::create_dir_all(&folder).expect("there before");
        let kept = prepare_folder_with(&folder, &places, (false, false), |_| Err(FolderRefusal::NotWritable), &report);
        assert_eq!(kept, Err(FolderRefusal::NotWritable));
        assert!(folder.exists(), "a folder it did not make stays");
        let linked = base.join("Linked");
        scratch.junction(&linked, &folder);
        let moved = prepare_folder(&linked.join("Hexway"), &places, (false, false), &report);
        assert_eq!(moved, Err(FolderRefusal::Link), "moved");
    }

    #[test]
    fn the_probe_refuses_a_drive_that_keeps_no_second_name() {
        let scratch = ScratchFolder::new("folder_probe_links");
        let folder = scratch.path.join("Hexway");
        std::fs::create_dir_all(folder.join(".hexway-probe-link")).expect("a name the second name cannot take");
        assert_eq!(probe(&folder), Err(FolderRefusal::HardLinks));
        assert!(!folder.join(".hexway-probe").exists(), "the file it wrote goes");
    }
}
