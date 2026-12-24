//! A record's trust fingerprint: SHA-256 of its canonical text, written as 64
//! lower-case hex. The canonical text is the record's class, then every entry
//! whose key is not cosmetic, sorted by key, keys in lower case and values
//! exactly as stored, `%VAR%` and all, so a roamed `%USERPROFILE%` keeps one
//! fingerprint on every machine. Only the cosmetic list is left out, so an
//! unknown key, or a key of another kind, still changes the fingerprint and
//! makes the record ask. After the raw keys comes what actually runs, as the
//! reader resolved it: the target, the program, and the arguments in the
//! order they will be passed. So two files whose keys sort alike but run
//! differently never share a fingerprint. A routine's text is its own
//! followed by each step's, numbered in the order it runs; renumbering the
//! steps keeps the fingerprint, reordering them changes it.

// -- Crate Imports --
use crate::config::ini::IniSection;
use crate::config::start::{RunWindow, Runnable, StepRun, TileTarget};
use crate::sha256::sha256_hex;

/// The keys that change how a record looks or where a window goes, or say
/// where it came from, never what runs.
const COSMETIC_KEYS: [&str; 18] = [
    "name",
    "label",
    "icon",
    "icon_mode",
    "icon_plate",
    "icon_shape",
    "image_focus",
    "image_zoom",
    "color",
    "order",
    "parent",
    "size",
    "finish_on",
    "screen",
    "zone",
    "rect",
    "state",
    "origin",
];

/// A routine's shortcut decides how it is started, never what it runs.
const ROUTINE_SHORTCUT: &str = "hotkey";

/// A ring item's slot says where it shows, never what it opens.
const RING_SLOT: &str = "slot";
const RING_CLASSES: [&str; 2] = ["ring_item", "ring_inner"];

/// The canonical text of one record of class `class`.
pub(in crate::config) fn canonical_text(class: &str, section: &IniSection) -> String {
    let mut entries: Vec<(String, &str)> = section
        .entries()
        .iter()
        .map(|entry| (entry.key.to_ascii_lowercase(), entry.value.as_str()))
        .filter(|(key, _)| !COSMETIC_KEYS.contains(&key.as_str()))
        .filter(|(key, _)| !(class == "routine" && key == ROUTINE_SHORTCUT))
        .filter(|(key, _)| !(RING_CLASSES.contains(&class) && key == RING_SLOT))
        .collect();
    entries.sort();
    let mut text = format!("[{class}]\n");
    for (key, value) in entries {
        text.push_str(&key);
        text.push('=');
        text.push_str(value);
        text.push('\n');
    }
    text
}

/// What `run` resolves to, as lines after a `[runs]` marker no key can
/// spell.
pub(in crate::config) fn resolved_text(run: &Runnable) -> String {
    let mut text = String::from("[runs]\n");
    let mut line = |key: &str, value: &str| {
        text.push_str(key);
        text.push('=');
        text.push_str(value);
        text.push('\n');
    };
    match run {
        Runnable::Open { target, arguments } => {
            line("open", &target.to_text());
            arguments
                .iter()
                .for_each(|argument| line("argument", argument));
        }
        Runnable::Run {
            program,
            arguments,
            folder,
            window,
            elevated,
        } => {
            line("run", program);
            arguments
                .iter()
                .for_each(|argument| line("argument", argument));
            line("folder", folder.as_deref().unwrap_or(""));
            let shown = match window {
                RunWindow::Normal => "normal",
                RunWindow::Terminal => "terminal",
                RunWindow::Hidden => "hidden",
            };
            line("window", shown);
            line("elevated", if *elevated { "true" } else { "false" });
        }
        Runnable::Action(action) => line("action", action),
        Runnable::Search(query) => line("search", query),
    }
    text
}

/// What a step resolves to.
pub(in crate::config) fn resolved_step_text(run: &StepRun) -> String {
    match run {
        StepRun::Do(run) => resolved_text(run),
        StepRun::Command(id) => format!("[runs]\ncommand={id}\n"),
        StepRun::Wait(milliseconds) => format!("[runs]\nwait={milliseconds}\n"),
        StepRun::Hive(id) => format!("[runs]\nhive={id}\n"),
    }
}

/// What a tile opening `target` resolves to.
pub(in crate::config) fn resolved_open_text(target: &TileTarget) -> String {
    format!("[runs]\nopen={}\n", target.to_text())
}

/// The fingerprint of a routine as it runs: `stored`, its fingerprint as
/// written, while every step runs as written; else that followed by what
/// each step of `rematched`, by its place in the run, runs instead.
pub(in crate::config) fn ran_fingerprint(stored: &str, rematched: &[(usize, &Runnable)]) -> String {
    if rematched.is_empty() {
        return stored.to_owned();
    }
    let mut texts = vec![stored.to_owned()];
    for (index, run) in rematched {
        texts.push(format!("[step]\nindex={index}\n"));
        texts.push(resolved_text(run));
    }
    fingerprint_of(&texts)
}

/// The fingerprint of canonical texts joined in order.
pub(in crate::config) fn fingerprint_of(texts: &[String]) -> String {
    sha256_hex(texts.concat().as_bytes())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{canonical_text, fingerprint_of};
    use crate::config::decode::decode;
    use crate::config::ini::{IniDocument, parse};

    fn document(text: &str) -> IniDocument {
        let decoded = decode(text.as_bytes()).expect("the fixture decodes");
        parse(&decoded, &mut Vec::new())
    }

    fn fingerprint(text: &str) -> String {
        let parsed = document(text);
        let texts: Vec<String> = parsed
            .sections()
            .iter()
            .map(|section| {
                let class = section.name.split('.').next().unwrap_or_default();
                canonical_text(&class.to_ascii_lowercase(), section)
            })
            .collect();
        fingerprint_of(&texts)
    }

    const COMMAND: &str = "[command.c3]\nname = Clean build\nkind = run\nprogram = cargo\n\
                           argument.1 = build\nfolder = %USERPROFILE%\\Dev\n";

    #[test]
    fn the_canonical_text_is_sorted_lower_case_and_skips_cosmetic_keys() {
        let parsed = document(
            "[command.c3]\nName = X\nKind = run\nProgram = cargo\nicon = glyph:bolt\n\
             Argument.1 = build\norder = 4\n",
        );
        let text = canonical_text("command", &parsed.sections()[0]);
        assert_eq!(
            text,
            "[command]\nargument.1=build\nkind=run\nprogram=cargo\n"
        );
    }

    #[test]
    fn a_fingerprint_is_pinned_so_an_upgrade_never_revokes_trust() {
        // A change to the canonical text or the hash breaks this, and with it
        // every trust.ini entry already written.
        assert_eq!(
            fingerprint(COMMAND),
            "1d7c816ed654c98655c1691c89bd541ec468a78aa6e90710a53c20c0c17de050"
        );
    }

    #[test]
    fn cosmetic_edits_keep_the_fingerprint_and_what_runs_changes_it() {
        let base = fingerprint(COMMAND);
        let renamed = COMMAND.replace("Clean build", "Release build");
        assert_eq!(fingerprint(&renamed), base);
        let restyled = format!("{COMMAND}icon = glyph:bolt\ncolor = slate\nsize = wide\n");
        assert_eq!(fingerprint(&restyled), base);
        let argument = COMMAND.replace("argument.1 = build", "argument.1 = clean");
        assert_ne!(fingerprint(&argument), base);
        let unknown = format!("{COMMAND}hotkey = ctrl+alt+b\n");
        assert_ne!(fingerprint(&unknown), base, "an unknown key makes it ask");
        let stray = format!("{COMMAND}target = path:C:\\x\n");
        assert_ne!(
            fingerprint(&stray),
            base,
            "a key of another kind still counts"
        );
    }

    #[test]
    fn variables_are_fingerprinted_as_written() {
        let expanded = COMMAND.replace("%USERPROFILE%", "C:\\Users\\someone");
        assert_ne!(fingerprint(&expanded), fingerprint(COMMAND));
    }
}
