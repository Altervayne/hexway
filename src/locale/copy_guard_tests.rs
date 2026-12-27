//! The guard against English-only text: no literal a person could read lives
//! in the source outside the catalog, apart from those listed with the reason
//! each stays. In the interface and the application, a literal that reads as
//! words, or any word passed where text is drawn or worded, is flagged; in
//! the config and platform layers, a literal in a place that reaches the
//! screen (a name or label, a fallback name, the Open dialog's words). Test
//! items, comments, attributes and error-stream text are left out.

// -- Crate Imports --
use super::source_lines_tests::{literals, shown_lines};
use super::source_scan_tests::source_files;

/// Literals that look like text but are not shown to anyone: the reason
/// each stays where it is.
const NOT_COPY: [(&str, &str); 33] = [
    ("Windows names no folder for update.ini", "why a version is not skipped, in Setup's report"),
    ("{version} is no version", "why a version is not skipped, in Setup's report"),
    ("Hexway sign-in", "the sign-in task's name, which finds it again, the same in every language"),
    ("Hexspan", "a module's name and its folders' name, the same in every language"),
    ("Progman", "the desktop's window class name"),
    ("WorkerW", "the desktop's window class name"),
    ("Hexway", "the name of Hexway's own folders, the same in every language"),
    ("Hexpick", "a module's name and its folders' name, the same in every language"),
    ("Hexsnap", "a module's name and its folders' name, the same in every language"),
    ("Hexboard", "a module's name and its folders' name, the same in every language"),
    (r"Hexpick\settings.ini", "where Hexpick's settings file sits, in the error stream"),
    (r"Hexsnap\settings.ini", "where Hexsnap's settings file sits, in the error stream"),
    (r"Hexboard\settings.ini", "where Hexboard's settings file sits, in the error stream"),
    ("Microsoft.Windows.ControlPanel", "an app's id in the installed apps list"),
    ("Microsoft.Windows.Explorer", "File Explorer's app id, which its jump list is kept under"),
    ("ApplicationFrameWindow", "a window class name"),
    ("Windows.UI.Core.CoreWindow", "a window class name"),
    ("Quiet mode", "a hotkey's owner, in the error stream"),
    ("CabinetWClass", "a window class name"),
    ("HexwayBarWindow", "Hexway's own window class name"),
    ("emptied outside Hexway", "part of an error stream line"),
    (
        "Start's hotkey already uses it",
        "why a hotkey failed, in the error stream",
    ),
    (
        "another app already uses it",
        "why a hotkey failed, in the error stream",
    ),
    (
        "failed to spawn worker thread '{worker_name}': {reason}",
        "an error the error stream prints",
    ),
    ("screen.{id}", "a settings.ini section, shown as written"),
    ("hive.{id}", "a settings.ini section, shown as written"),
    ("command.{id}", "a settings.ini section, shown as written"),
    ("0x{code:08X}", "a Windows error code"),
    ("#RRGGBB", "a colour's notation, the same in every language"),
    (
        "one of its steps in settings.ini is not usable; the warning for that line says why",
        "part of an error stream line",
    ),
    ("Taskbar settings", "a launch's name in the error stream"),
    ("Put windows back", "a hotkey's owner in the error stream"),
    (
        "the hotkey for {owner} already uses it",
        "why a hotkey failed, in the error stream",
    ),
];

/// Calls and fields that put their text on the screen.
const SHOWN_AT: [&str; 13] = [
    "draw_text(",
    "draw_keycap(",
    "text_button(",
    "MenuRow::new(",
    "Phrase::verbatim(",
    "label:",
    "text:",
    "note:",
    "title:",
    "detail:",
    "question:",
    "placeholder",
    ".with(\"",
];

/// Lines whose literals are names of things, never words: key declarations,
/// launch names for the error stream, render-failure notes, and the shell
/// trace's lines, which only reach the error stream.
const NOT_TEXT_LINES: [&str; 7] = [
    "Key::new(",
    "request_launch(",
    "note_render_failure",
    "trace_menu_hold(",
    "trace_click(",
    "trace_jump_list(",
    "trace_start(",
];

/// `literal` with its `{placeholder}` names taken out.
fn without_placeholders(literal: &str) -> String {
    let mut kept = String::with_capacity(literal.len());
    let mut in_braces = false;
    for character in literal.chars() {
        match character {
            '{' => in_braces = true,
            '}' => in_braces = false,
            _ if !in_braces => kept.push(character),
            _ => {}
        }
    }
    kept
}

/// Whether a literal looks like words a person reads.
fn looks_like_copy(literal: &str) -> bool {
    let words: Vec<&str> = literal.split(' ').collect();
    let two_words = words.windows(2).any(|pair| {
        let is_word =
            |word: &str| word.len() >= 2 && word.bytes().all(|byte| byte.is_ascii_alphabetic());
        is_word(pair[0].trim_end_matches([',', '.', ':', '?']))
            && is_word(pair[1].trim_end_matches([',', '.', ':', '?']))
    });
    let capitalised = literal.len() >= 2
        && literal.starts_with(|first: char| first.is_ascii_uppercase())
        && literal[1..].starts_with(|second: char| second.is_ascii_lowercase());
    two_words || capitalised
}

/// Whether a literal holds a word: a letter outside its placeholders.
fn has_word(literal: &str) -> bool {
    without_placeholders(literal)
        .chars()
        .any(char::is_alphabetic)
}

/// The placeholder names a line gives phrase values for: the literal right
/// after each `.with("`, `.with_copy("` and the like.
fn placeholder_names(line: &str) -> Vec<&str> {
    line.match_indices(".with")
        .filter_map(|(at, _)| {
            let rest = &line[at + ".with".len()..];
            let rest = rest.trim_start_matches(|character: char| {
                character == '_' || character.is_ascii_lowercase()
            });
            let rest = rest.strip_prefix("(\"")?;
            rest.split('"').next()
        })
        .collect()
}

/// The literals on an interface or application line a person could read.
/// A line starting an error-stream line (`hexway: ...`) holds none.
fn interface_text(line: &str) -> Vec<&str> {
    let shown_at = SHOWN_AT.iter().any(|at| line.contains(at));
    let names = placeholder_names(line);
    literals(line)
        .into_iter()
        .filter(|text| !names.contains(text) && !text.starts_with("hexway: "))
        .filter(|text| looks_like_copy(text) || (shown_at && has_word(text)))
        .collect()
}

/// The literals on a config or platform line that reach the screen and read
/// as words: a name, label or title constant or field, a fallback name, the
/// Open dialog's words. A file's own key names (`label`) are not words.
fn screen_text(line: &str) -> Vec<&str> {
    let trimmed = line.trim_start();
    let declared = trimmed.split(':').next().unwrap_or("");
    let named_const = declared.contains("const ")
        && ["NAME", "LABEL", "TITLE"]
            .iter()
            .any(|word| declared.contains(word));
    let field = ["label:", "title:", "name:", "text:"]
        .iter()
        .any(|field| trimmed.starts_with(field));
    let fallback = trimmed.contains("unwrap_or");
    let dialog = trimmed.contains("SetTitle(") || trimmed.contains("pszName:");
    if !(named_const || field || fallback || dialog) {
        return Vec::new();
    }
    literals(line)
        .into_iter()
        .filter(|text| looks_like_copy(text))
        .collect()
}

#[test]
fn no_english_text_lives_outside_the_catalog() {
    let mut found = Vec::new();
    for (file, contents) in source_files() {
        let interface = file.starts_with("src/ui/") || file.starts_with("src/app/");
        let screen = file.starts_with("src/config/") || file.starts_with("src/platform/");
        let test_file = file.ends_with("_tests.rs")
            || file.ends_with("test_model.rs")
            || file.ends_with("_harness.rs");
        if !(interface || screen) || test_file {
            continue;
        }
        for (number, line) in shown_lines(&contents) {
            if NOT_TEXT_LINES.iter().any(|marker| line.contains(marker)) {
                continue;
            }
            let texts = if interface {
                interface_text(line)
            } else {
                screen_text(line)
            };
            for text in texts {
                if !NOT_COPY.iter().any(|(allowed, _)| *allowed == text) {
                    found.push(format!("{file}:{number}: \"{text}\""));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "text outside locales/en.txt:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_guard_catches_a_word_wherever_a_person_would_read_it() {
    assert_eq!(
        interface_text("    draw_text(\"select\", style)"),
        ["select"]
    );
    assert_eq!(
        interface_text("    label: \"Close all windows\".to_owned(),"),
        ["Close all windows"]
    );
    assert_eq!(interface_text("    .with(\"name\", \"Work\")"), ["Work"]);
    assert!(interface_text("    .with(\"name\", name)").is_empty());
    assert!(interface_text("    label: Phrase::new(KEY).with_copy(\"setting\", step),").is_empty());
    assert!(
        interface_text("    let line = format!(\"hexway: the hotkey {chord} failed\");").is_empty()
    );
    assert!(interface_text("    format!(\"{count}/{all}\")").is_empty());
    assert_eq!(
        screen_text("const DEFAULT_HIVE_NAME: &str = \"Hive\";"),
        ["Hive"]
    );
    assert_eq!(
        screen_text("    pub const DEFAULT_LABEL: &str = \"Files\";"),
        ["Files"]
    );
    assert_eq!(
        screen_text("    .unwrap_or_else(|| \"Folder\".to_owned())"),
        ["Folder"]
    );
    assert!(screen_text("const KEY_LABEL: &str = \"label\";").is_empty());
    assert!(screen_text("    \"lock\" => QuickAction::Lock,").is_empty());
}
