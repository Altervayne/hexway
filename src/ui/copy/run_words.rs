//! What runs, worded: the full line the ask shows for a quick command or a
//! step (every argument, the folder, how it shows), a quick command's short
//! line in Start, and a length of time in seconds. Paths, programs and
//! arguments are echoed as written; only the words around them translate.

// -- Crate Imports --
use super::Phrase;
use super::action_names::builtin_name;
use crate::config::{CommandLine, RunWindow, Runnable, TileTarget, quoted_if_spaced};
use crate::locale::{Catalog, TemplateKey, TextKey};

const OPENS_APP: TemplateKey<2> = TemplateKey::new("run.opens_app", ["app", "arguments"]);
const OPENS: TemplateKey<2> = TemplateKey::new("run.opens", ["target", "arguments"]);
const RUNS: TemplateKey<2> = TemplateKey::new("run.runs", ["program", "arguments"]);
const RUNS_HIDDEN: TemplateKey<2> = TemplateKey::new("run.runs_hidden", ["program", "arguments"]);
const RUNS_TERMINAL: TemplateKey<2> =
    TemplateKey::new("run.runs_terminal", ["program", "arguments"]);
const RUNS_ELEVATED: TemplateKey<2> =
    TemplateKey::new("run.runs_elevated", ["program", "arguments"]);
const IN_FOLDER: TemplateKey<2> = TemplateKey::new("run.in_folder", ["line", "folder"]);
const ACTION: TemplateKey<1> = TemplateKey::new("run.action", ["action"]);
const SEARCHES: TemplateKey<1> = TemplateKey::new("run.searches", ["query"]);
const LINE_RUNS: TemplateKey<1> = TemplateKey::new("command.line.runs", ["line"]);
const LINE_RUNS_HIDDEN: TemplateKey<1> = TemplateKey::new("command.line.runs_hidden", ["line"]);
const LINE_ACTION: TextKey = TextKey::new("command.line.action");
const SECONDS: TemplateKey<1> = TemplateKey::new("common.seconds", ["value"]);
const UNDER_A_TENTH: TextKey = TextKey::new("common.under_a_tenth");

/// Every argument, each after a space, quoted when it holds one.
fn arguments_text(arguments: &[String]) -> String {
    arguments
        .iter()
        .map(|argument| format!(" {}", quoted_if_spaced(argument)))
        .collect()
}

/// What `run` does, in full, as written; an app by the name `app_name`
/// lists it by, or as written when it is not installed here.
pub fn describe_run(
    run: &Runnable,
    catalog: &Catalog,
    app_name: &dyn Fn(&str) -> Option<String>,
) -> String {
    match run {
        Runnable::Open { target, arguments } => {
            let arguments = arguments_text(arguments);
            match target {
                TileTarget::App(name) => {
                    let shown = app_name(name).unwrap_or_else(|| name.clone());
                    catalog.fill(OPENS_APP, [&shown, &arguments])
                }
                TileTarget::Path(path) | TileTarget::Url(path) => {
                    catalog.fill(OPENS, [path, &arguments])
                }
                other => catalog.fill(OPENS, [&other.to_text(), &arguments]),
            }
        }
        Runnable::Run {
            program,
            arguments,
            folder,
            window,
            elevated,
        } => {
            let how = match (window, elevated) {
                (_, true) => RUNS_ELEVATED,
                (RunWindow::Hidden, false) => RUNS_HIDDEN,
                (RunWindow::Terminal, false) => RUNS_TERMINAL,
                (RunWindow::Normal, false) => RUNS,
            };
            let line = catalog.fill(
                how,
                [&quoted_if_spaced(program), &arguments_text(arguments)],
            );
            match folder {
                Some(folder) => catalog.fill(IN_FOLDER, [&line, folder]),
                None => line,
            }
        }
        Runnable::Action(token) => {
            // An action this build does not know reads as its token, spaced.
            let action = builtin_name(token).map_or_else(
                || token.replace('_', " "),
                |name| catalog.text(name).to_owned(),
            );
            catalog.fill(ACTION, [&action])
        }
        Runnable::Search(query) => catalog.fill(SEARCHES, [query]),
    }
}

/// A quick command's one line in Start.
pub fn command_line(line: &CommandLine, catalog: &Catalog) -> String {
    match line {
        CommandLine::Opens(target) => catalog.fill(OPENS, [target, ""]),
        CommandLine::Runs {
            hidden: false,
            line,
        } => catalog.fill(LINE_RUNS, [line]),
        CommandLine::Runs { hidden: true, line } => catalog.fill(LINE_RUNS_HIDDEN, [line]),
        CommandLine::Action => catalog.text(LINE_ACTION).to_owned(),
        CommandLine::Searches(query) => catalog.fill(SEARCHES, [query]),
    }
}

/// A length of time in seconds, to the tenth and never rounded up: "3 s",
/// "0.5 s", and "under 0.1 s" for anything shorter but not none.
pub fn seconds_phrase(milliseconds: u64) -> Phrase {
    let tenths = milliseconds / 100;
    let value = match (tenths, tenths % 10) {
        (0, _) if milliseconds > 0 => return Phrase::new(UNDER_A_TENTH),
        (_, 0) => (tenths / 10).to_string(),
        (_, tenth) => format!("{}.{tenth}", tenths / 10),
    };
    Phrase::new(SECONDS).with_decimal("value", value)
}

/// `seconds_phrase` in `catalog`'s language.
pub fn seconds_text(milliseconds: u32, catalog: &Catalog) -> String {
    seconds_phrase(u64::from(milliseconds)).render(catalog)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{describe_run, seconds_text};
    use crate::config::{RunWindow, Runnable};
    use crate::locale::Catalog;

    #[test]
    fn a_description_shows_everything_that_runs() {
        let run = Runnable::Run {
            program: "cargo".to_owned(),
            arguments: vec!["build".to_owned(), "my crate".to_owned()],
            folder: Some("%USERPROFILE%\\Dev".to_owned()),
            window: RunWindow::Hidden,
            elevated: false,
        };
        assert_eq!(
            describe_run(&run, Catalog::english(), &|_| None),
            "Runs hidden: cargo build \"my crate\" (in %USERPROFILE%\\Dev)"
        );
    }

    #[test]
    fn an_action_reads_by_its_name_or_its_spaced_token() {
        let known = Runnable::Action("shut_down".to_owned());
        let unknown = Runnable::Action("foo_bar".to_owned());
        assert_eq!(
            describe_run(&known, Catalog::english(), &|_| None),
            "Hexway action: Shut down"
        );
        assert_eq!(
            describe_run(&unknown, Catalog::english(), &|_| None),
            "Hexway action: foo bar"
        );
    }

    #[test]
    fn an_app_reads_by_its_listed_name_or_as_written() {
        let run = Runnable::Open {
            target: crate::config::TileTarget::App("Contoso.App!Main".to_owned()),
            arguments: Vec::new(),
        };
        let listed = |_: &str| Some("Contoso".to_owned());
        assert_eq!(
            describe_run(&run, Catalog::english(), &listed),
            "Opens app Contoso"
        );
        assert_eq!(
            describe_run(&run, Catalog::english(), &|_| None),
            "Opens app Contoso.App!Main"
        );
    }

    #[test]
    fn seconds_show_with_the_language_decimal_mark() {
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(seconds_text(1500, Catalog::english()), "1.5 s");
        assert_eq!(seconds_text(1500, french), "1,5\u{a0}s");
        assert_eq!(seconds_text(3000, Catalog::english()), "3 s");
    }
}
