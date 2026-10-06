//! The configuration model and its loader. Holds the persisted `AppConfig` and
//! the per-monitor docking preferences, read once from a human-editable INI file
//! at startup. Loading never fails: a missing or undecodable file runs on
//! defaults, and a faulty section is dropped and reported on stderr while the
//! rest of the file still applies, so a bad file never stops the bar from
//! running. A leaf module: pure std, no `unsafe`, and it names no
//! `ui`/`app`/`render` type; the app maps these values outward at construction.

// -- Std Imports --
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

// -- Crate Imports --
mod app_config;
mod decode;
mod diagnostic;
mod docking;
mod ini;
mod line_kind;
mod mapping;
mod section_class;
mod values;

// The persisted model, assembled by the loader and mapped outward by `AppState`
// at construction. `BarConfig`/`LauncherConfig`/`MonitoringConfig` are reached
// through `AppConfig`'s fields, so they need no separate re-export.
pub use app_config::AppConfig;

// `DockEdge` is shared: `AppState` reads it per monitor and the platform appbar
// maps it to an `ABE_*` edge. `AppState` plans its bars against the
// `DockingConfiguration`, merging each monitor through `preference_or_default`.
#[cfg(test)]
pub use docking::MonitorDockingPreference;
pub use docking::{DockEdge, DockingConfiguration};

// ##########
// # Loader #
// ##########

/// The roaming per-user config path, `%APPDATA%\Hexway\config.ini`.
///
/// `%APPDATA%` (Roaming) is the conventional store for hand-editable per-user
/// application config on Windows, and reading it from the environment keeps
/// `config` free of any FFI or `windows` dependency. An interactive desktop
/// session always sets it; if it is somehow absent there is no path to resolve
/// and the caller has nothing to load, so it falls back to defaults.
pub fn default_config_path() -> Option<PathBuf> {
    let roaming_application_data = std::env::var("APPDATA").ok()?;
    let mut path = PathBuf::from(roaming_application_data);
    path.push("Hexway");
    path.push("config.ini");
    Some(path)
}

/// Load the configuration from a file, degrading to defaults on every failure.
///
/// This is infallible to its caller by design: a missing file is a silent
/// first-run default (with a friendly hint), an unreadable or undecodable file
/// logs house-style and still returns a running config, and every faulty line is
/// reported while the rest of the file applies. The only place the loader
/// prints. The path is a parameter, not hard-coded, leaving a seam for a future
/// `--config`/portable-mode override. It never opens the file for writing, so it
/// can never clobber the user's file.
pub fn load(path: &Path) -> AppConfig {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(read_error) if read_error.kind() == ErrorKind::NotFound => {
            eprintln!(
                "hexway: no config at {}; using defaults (create it to customise)",
                path.display()
            );
            return AppConfig::default();
        }
        Err(read_error) => {
            eprintln!(
                "hexway: could not read config at {}: {read_error}; using defaults",
                path.display()
            );
            return AppConfig::default();
        }
    };

    let text = match decode::decode(&bytes) {
        Ok(text) => text,
        Err(undecodable) => {
            eprintln!(
                "hexway: config at {} {undecodable}. Using defaults",
                path.display()
            );
            return AppConfig::default();
        }
    };

    let mut diagnostics = Vec::new();
    let document = ini::parse(&text, &mut diagnostics);
    let config = mapping::map_document(&document, &mut diagnostics);

    let file_name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    for line in diagnostic::report_lines(&file_name, diagnostics) {
        eprintln!("{line}");
    }
    config
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AppConfig, load};
    use std::path::PathBuf;

    // Each file holds one concern of the loader; the cap counts the lines above a
    // file's test module and applies to every `.rs` file in this directory, so a
    // new one is covered without being listed.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    // The test module is an unindented `#[cfg(test)]` on `mod tests`, on one line
    // or two. Any other `#[cfg(test)]` item counts as code.
    const TEST_ATTRIBUTE: &str = "#[cfg(test)]";

    /// A uniquely named scratch directory under the system temp directory,
    /// removed on drop even when an assertion fails. Tests run in parallel in one
    /// process, so the name carries both the process id and the test name.
    struct ScratchDirectory {
        path: PathBuf,
    }

    impl ScratchDirectory {
        fn new(test_name: &str) -> ScratchDirectory {
            let path = std::env::temp_dir().join(format!(
                "hexway-config-test-{}-{test_name}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).expect("scratch directory is creatable");
            ScratchDirectory { path }
        }

        fn write(&self, file_name: &str, bytes: &[u8]) -> PathBuf {
            let file_path = self.path.join(file_name);
            std::fs::write(&file_path, bytes).expect("scratch file is writable");
            file_path
        }
    }

    impl Drop for ScratchDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    /// The lines above a file's test module, or every line when it has none.
    fn code_line_count(contents: &str) -> usize {
        let lines: Vec<&str> = contents.lines().collect();
        (0..lines.len())
            .find(|&index| starts_test_module(&lines[index..]))
            .unwrap_or(lines.len())
    }

    fn starts_test_module(lines: &[&str]) -> bool {
        match lines {
            [attribute, module, ..] if *attribute == TEST_ATTRIBUTE && is_test_module(module) => {
                true
            }
            [line, ..] => line
                .strip_prefix(TEST_ATTRIBUTE)
                .is_some_and(|rest| is_test_module(rest.trim_start())),
            [] => false,
        }
    }

    fn is_test_module(line: &str) -> bool {
        matches!(line.trim_end(), "mod tests {" | "mod tests;")
    }

    #[test]
    fn missing_file_yields_defaults() {
        let scratch = ScratchDirectory::new("missing_file_yields_defaults");
        assert_eq!(load(&scratch.path.join("config.ini")), AppConfig::default());
    }

    #[test]
    fn utf16_file_on_disk_loads() {
        let scratch = ScratchDirectory::new("utf16_file_on_disk_loads");
        let bytes: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(
                "[bar]\r\nthickness_logical_pixels = 72\r\n"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            )
            .collect();
        let config = load(&scratch.write("config.ini", &bytes));
        assert_eq!(config.bar.thickness_logical_pixels, 72.0);
    }

    #[test]
    fn utf32_file_yields_defaults() {
        let scratch = ScratchDirectory::new("utf32_file_yields_defaults");
        let bytes: Vec<u8> = [0xFF, 0xFE, 0x00, 0x00]
            .into_iter()
            .chain(
                "[bar]\n"
                    .chars()
                    .flat_map(|character| (character as u32).to_le_bytes()),
            )
            .collect();
        assert_eq!(
            load(&scratch.write("config.ini", &bytes)),
            AppConfig::default()
        );
    }

    #[test]
    fn every_config_file_stays_within_the_line_cap() {
        let config_directory = concat!(env!("CARGO_MANIFEST_DIR"), "/src/config");
        let entries = std::fs::read_dir(config_directory).expect("config directory is readable");
        let mut checked_file_count = 0;
        for entry in entries {
            let path = entry.expect("config directory entry is readable").path();
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let contents = std::fs::read_to_string(&path).expect("config file is readable");
            let file_name = path.file_name().unwrap_or_default().to_string_lossy();
            let code_line_count = code_line_count(&contents);
            assert!(
                code_line_count <= MAXIMUM_CODE_LINES_PER_FILE,
                "src/config/{file_name} has {code_line_count} lines above its tests, over the \
                 cap of {MAXIMUM_CODE_LINES_PER_FILE}"
            );
            checked_file_count += 1;
        }
        assert!(
            checked_file_count > 0,
            "no .rs file found in {config_directory}, so the line cap checked nothing"
        );
    }

    #[test]
    fn line_cap_counts_past_a_stray_test_attribute() {
        let contents = "//! A module.\n\
                        #[cfg(test)]\n\
                        fn helper() {}\n\
                        fn code() {}\n\
                        \n\
                        #[cfg(test)]\n\
                        mod tests {\n\
                        }\n";
        assert_eq!(code_line_count(contents), 5);
        assert_eq!(
            code_line_count("fn a() {}\n#[cfg(test)]\nfn helper() {}\n"),
            3
        );
        assert_eq!(code_line_count("fn a() {}\n#[cfg(test)]\nmod tests;\n"), 1);
        assert_eq!(
            code_line_count("fn a() {}\n#[cfg(test)] mod tests {\n}\n"),
            1
        );
        assert_eq!(
            code_line_count("fn a() {\n    #[cfg(test)]\n    mod tests {}\n}\n"),
            4
        );
    }
}
