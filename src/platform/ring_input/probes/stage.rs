//! The processes of a probe. Each actor is this same test program started
//! again with its part in its environment (`part`); it says what happens to
//! it, a line at a time, in a file the probe reads (`actor`), so one started by
//! another account level is heard the same way. A word file tells an actor to
//! act or to stop, and one left alone ends by itself.

// -- Std Imports --
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

// -- Crate Imports --
use super::actor::Actor;
use super::hands;

/// `CREATE_NO_WINDOW`: no console steals the front.
const NO_CONSOLE: u32 = 0x0800_0000;
/// How a test program is asked for the actor alone.
const ACTOR_ARGUMENTS: [&str; 4] = ["platform::ring_input::probes::actor", "--exact", "--ignored", "--nocapture"];
const TASK: &str = "HexwayRingProbe";

/// The folder one probe's actors speak in, removed at its end.
pub(super) struct Stage {
    folder: PathBuf,
}

impl Stage {
    /// A folder no earlier probe of this run used: a word file left in one,
    /// such as the last app's `stop`, would end an actor of the same name.
    pub(super) fn new() -> Stage {
        static BUILT: AtomicUsize = AtomicUsize::new(0);
        let number = BUILT.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("hexway-ring-probe-{}-{number}", std::process::id()));
        // One a killed run left under the same process number.
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        Stage { folder }
    }

    fn variables(&self, name: &str, part: &str, settings: &[(&str, &str)]) -> Vec<(String, String)> {
        let own = [("HEXWAY_RING_STAGE", self.folder.to_str().expect("a readable path")), ("HEXWAY_RING_NAME", name)];
        own.iter()
            .chain(&[("HEXWAY_RING_PART", part)])
            .chain(settings)
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    /// Start `part` as `name` and wait until its window is up.
    pub(super) fn cast(&self, name: &str, part: &str, settings: &[(&str, &str)]) -> Actor {
        let child = Command::new(std::env::current_exe().expect("the test program"))
            .args(ACTOR_ARGUMENTS)
            .envs(self.variables(name, part, settings))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(NO_CONSOLE)
            .spawn()
            .expect("an actor");
        Actor::ready(self.folder.clone(), name, Some(child))
    }

    /// As `cast`, without this process's administrator rights: through a task
    /// of the same account that runs with the least ones.
    pub(super) fn cast_limited(&self, name: &str, part: &str, settings: &[(&str, &str)]) -> Actor {
        let program = std::env::current_exe().expect("the test program");
        let mut script = String::from("@echo off\r\n");
        for (key, value) in self.variables(name, part, settings) {
            script.push_str(&format!("set \"{key}={value}\"\r\n"));
        }
        script.push_str(&format!("\"{}\" {}\r\n", program.display(), ACTOR_ARGUMENTS.join(" ")));
        let path = self.folder.join(format!("{name}.cmd"));
        std::fs::write(&path, script).expect("the task's script");
        // Run by the script host, hidden: a task shows its own console, which
        // opens over the probe's app and takes the click meant for it.
        let hidden = self.folder.join(format!("{name}.vbs"));
        let line = format!("CreateObject(\"WScript.Shell\").Run \"\"\"{}\"\"\", 0, False\r\n", path.display());
        std::fs::write(&hidden, line).expect("the task's hidden start");
        let run = format!("wscript.exe //B \"{}\"", hidden.display());
        let made = tasks(&["/create", "/f", "/tn", TASK, "/sc", "once", "/st", "00:00", "/rl", "limited", "/it", "/tr", &run]);
        assert!(made && tasks(&["/run", "/tn", TASK]), "the task that drops the rights could not run");
        Actor::ready(self.folder.clone(), name, None)
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        hands::let_go_of_everything();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// End and remove the task `cast_limited` made.
pub(super) fn end_task() {
    tasks(&["/end", "/tn", TASK]);
    tasks(&["/delete", "/f", "/tn", TASK]);
}

fn tasks(arguments: &[&str]) -> bool {
    let run = Command::new("schtasks.exe").args(arguments).creation_flags(NO_CONSOLE).output();
    run.is_ok_and(|output| output.status.success())
}
