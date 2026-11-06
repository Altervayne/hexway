//! The account's logon task, which starts Hexway as the person signs in:
//! the Task Scheduler starts it alongside Explorer, where a `Run` value
//! waits in Explorer's own queue of startup apps. One task per account, in
//! the root folder, named with the account's SID: the root folder is shared
//! by every account, and a standard account cannot make a folder of its own
//! there. The definition is XML built by a pure function, so every flag
//! reads as text: started at this account's logon, the account named
//! `DOMAIN\user` as Windows' own tasks name it, with its own interactive
//! token and least privilege, never stopped for a battery or a time limit,
//! never restarted by itself, a second start ignored while one runs, and at
//! normal priority, which every program Hexway starts inherits. Registered
//! again, a task the person turned off stays off unless the caller turns it
//! on. Called on a thread inside a COM apartment.

// -- Std Imports --
use std::path::Path;

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::TaskScheduler::{
    ITaskFolder, ITaskService, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::BSTR;

// -- Crate Imports --
use super::account::{account_name, current_user_sid};
use super::run_at_sign_in::program_command;

/// The start of the task's name; the account's SID follows.
const TASK_NAME: &str = "Hexway sign-in";

/// The Task Scheduler's root folder.
const ROOT_FOLDER: &str = "\\";

/// What the task starts, as registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskEntry {
    /// The program, quoted, as a `Run` command names one.
    pub command: String,
    pub arguments: String,
    /// The person can turn the task off in Task Scheduler.
    pub enabled: bool,
}

/// Why the task could not be read or changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskFailed {
    /// This account's SID, which names the task, or its name, which the
    /// task starts for, could not be read.
    NoAccount,
    /// The Task Scheduler refused `step`, with its HRESULT.
    Refused { step: &'static str, code: u32 },
}

impl std::fmt::Display for TaskFailed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TaskFailed::NoAccount => write!(formatter, "this account's SID or name cannot be read"),
            TaskFailed::Refused { step, code } => {
                write!(formatter, "the Task Scheduler refused to {step} (hresult 0x{code:08X})")
            }
        }
    }
}

/// What this account's task starts, or `None` when there is none.
pub fn read_sign_in_task() -> Result<Option<TaskEntry>, TaskFailed> {
    SignInTask::this_account()?.read()
}

/// Register this account's task, or replace it, to start `program` with
/// `arguments` in the program's folder: turned on when `turn_on`, else on
/// unless the task there now is turned off.
pub fn write_sign_in_task(program: &Path, arguments: &str, turn_on: bool) -> Result<(), TaskFailed> {
    SignInTask::this_account()?.write(program, arguments, turn_on)
}

/// Delete this account's task. Deleting a task that is not there succeeds.
pub fn delete_sign_in_task() -> Result<(), TaskFailed> {
    SignInTask::this_account()?.delete()
}

/// One account's logon task: its name in the root folder, and the account
/// it starts for, as `DOMAIN\user`.
struct SignInTask {
    name: String,
    user: String,
}

impl SignInTask {
    fn this_account() -> Result<SignInTask, TaskFailed> {
        let sid = current_user_sid().ok_or(TaskFailed::NoAccount)?;
        let user = account_name().ok_or(TaskFailed::NoAccount)?;
        Ok(SignInTask { name: task_name(TASK_NAME, &sid), user })
    }

    /// The task's definition as registered and whether it is turned on, or
    /// `None` when there is none.
    fn registered(&self) -> Result<Option<(String, bool)>, TaskFailed> {
        let folder = root_folder()?;
        // SAFETY: COM calls on a thread inside an apartment; the name
        // outlives the call.
        unsafe {
            let task = match folder.GetTask(&BSTR::from(self.name.as_str())) {
                Ok(task) => task,
                Err(error) if is_absent(&error) => return Ok(None),
                Err(error) => return Err(refused("read the task")(error)),
            };
            let xml = task.Xml().map_err(refused("read the task"))?.to_string();
            let enabled = task.Enabled().map_err(refused("read the task"))?.as_bool();
            Ok(Some((xml, enabled)))
        }
    }

    fn read(&self) -> Result<Option<TaskEntry>, TaskFailed> {
        Ok(self.registered()?.map(|(xml, enabled)| {
            let text = |tag| element_text(&xml, tag).unwrap_or_default();
            TaskEntry { command: text("Command"), arguments: text("Arguments"), enabled }
        }))
    }

    fn write(&self, program: &Path, arguments: &str, turn_on: bool) -> Result<(), TaskFailed> {
        let existing = if turn_on { None } else { self.registered()?.map(|(_, enabled)| enabled) };
        let xml = task_xml(&self.user, program, arguments, stays_on(existing, turn_on));
        let folder = root_folder()?;
        let (name, xml) = (BSTR::from(self.name.as_str()), BSTR::from(xml));
        let none = VARIANT::default();
        // SAFETY: a COM call on a thread inside an apartment; every argument
        // outlives it. The account and password are left out: the
        // definition's principal names the account, with its interactive
        // token.
        let registered = unsafe {
            folder.RegisterTask(&name, &xml, TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none)
        };
        registered.map(|_| ()).map_err(refused("register the task"))
    }

    fn delete(&self) -> Result<(), TaskFailed> {
        let folder = root_folder()?;
        // SAFETY: a COM call on a thread inside an apartment; the name
        // outlives it.
        match unsafe { folder.DeleteTask(&BSTR::from(self.name.as_str()), 0) } {
            Err(error) if !is_absent(&error) => Err(refused("delete the task")(error)),
            _ => Ok(()),
        }
    }
}

/// The Task Scheduler's root folder, connected as this account.
fn root_folder() -> Result<ITaskFolder, TaskFailed> {
    // SAFETY: COM calls on a thread inside an apartment; every argument
    // outlives its call. Empty arguments connect to this PC as this account.
    unsafe {
        let service: ITaskService =
            CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).map_err(refused("start"))?;
        let none = VARIANT::default();
        service.Connect(&none, &none, &none, &none).map_err(refused("connect"))?;
        service.GetFolder(&BSTR::from(ROOT_FOLDER)).map_err(refused("open its root folder"))
    }
}

/// The failure of `step`, with the error's HRESULT.
fn refused(step: &'static str) -> impl Fn(windows::core::Error) -> TaskFailed {
    move |error| TaskFailed::Refused { step, code: error.code().0 as u32 }
}

/// Whether `error` says the task is not there.
fn is_absent(error: &windows::core::Error) -> bool {
    [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND].iter().any(|absent| error.code() == absent.to_hresult())
}

/// The name of the task that starts at the sign-in of the account `sid`.
fn task_name(start: &str, sid: &str) -> String {
    format!("{start} {sid}")
}

/// Whether the task is on once registered again: always when `turn_on`,
/// else as the task there now is, `existing`, and on when there is none.
fn stays_on(existing: Option<bool>, turn_on: bool) -> bool {
    turn_on || existing.unwrap_or(true)
}

/// The task's definition: at the logon of the account `user`, as that
/// account with its interactive token and least privilege, `program` with
/// `arguments`, in the program's folder, turned on as `enabled` says.
fn task_xml(user: &str, program: &Path, arguments: &str, enabled: bool) -> String {
    let folder = program.parent().map(|folder| folder.to_string_lossy().into_owned()).unwrap_or_default();
    let (user, command) = (xml_escaped(user), xml_escaped(&program_command(program)));
    let (arguments, folder) = (xml_escaped(arguments), xml_escaped(&folder));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{user}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{user}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>false</StartWhenAvailable>
    <Enabled>{enabled}</Enabled>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{command}</Command>
      <Arguments>{arguments}</Arguments>
      <WorkingDirectory>{folder}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#
    )
}

/// `text` with the characters XML reserves written as entities.
fn xml_escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

/// `text` with XML's entities read back; `&amp;` last, so an escaped entity
/// stays as written.
fn xml_unescaped(text: &str) -> String {
    let entities = [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&amp;", "&")];
    entities.iter().fold(text.to_owned(), |text, (entity, character)| text.replace(entity, character))
}

/// The text of the first element `tag` in `xml`, its entities read back.
fn element_text(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = start + xml[start..].find(&format!("</{tag}>"))?;
    Some(xml_unescaped(&xml[start..end]))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        SignInTask, TaskEntry, element_text, is_absent, stays_on, task_name, task_xml, xml_escaped, xml_unescaped,
    };
    use crate::platform::ComApartment;
    use crate::platform::account::{account_name, current_user_sid};
    use std::path::Path;
    use windows::Win32::Foundation::{E_ACCESSDENIED, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};

    const USER: &str = r"DESKTOP-1\Me";
    const SID: &str = "S-1-5-21-1-2-3-1001";
    const PROGRAM: &str = r"C:\Users\Me\AppData\Local\Programs\Hexway\hexway.exe";

    #[test]
    fn the_definition_holds_every_flag_and_never_a_restart() {
        let xml = task_xml(USER, Path::new(PROGRAM), "--sign-in", true);
        for flag in [
            "<LogonTrigger>\n      <Enabled>true</Enabled>\n      <UserId>DESKTOP-1\\Me</UserId>",
            "<UserId>DESKTOP-1\\Me</UserId>\n      <LogonType>InteractiveToken</LogonType>",
            "<RunLevel>LeastPrivilege</RunLevel>",
            "<MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>",
            "<DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>",
            "<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>",
            "<StartWhenAvailable>false</StartWhenAvailable>",
            "<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>",
            "<Priority>4</Priority>",
            "<Settings>\n    <MultipleInstancesPolicy>",
            "    <Enabled>true</Enabled>\n    <ExecutionTimeLimit>",
            "<Arguments>--sign-in</Arguments>",
            r"<WorkingDirectory>C:\Users\Me\AppData\Local\Programs\Hexway</WorkingDirectory>",
        ] {
            assert!(xml.contains(flag), "{flag}\n{xml}");
        }
        assert!(xml.contains(r"<Command>&quot;C:\Users\Me\AppData\Local\Programs\Hexway\hexway.exe&quot;</Command>"));
        for absent in ["RestartOnFailure", "<Delay>", "HighestAvailable", "Password", "S4U"] {
            assert!(!xml.contains(absent), "{absent}");
        }
        assert_eq!(xml.matches("<Exec>").count(), 1, "one action");
        assert_eq!(xml.matches("<LogonTrigger>").count(), 1, "one trigger");
        assert!(!xml.contains(SID), "the SID names the task, never its account");
    }

    #[test]
    fn the_definition_is_a_version_one_point_two_task_whose_action_runs_as_its_principal() {
        let xml = task_xml(USER, Path::new(PROGRAM), "--sign-in", true);
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-16\"?>\n"), "{xml}");
        let task = r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">"#;
        assert!(xml.contains(task), "{xml}");
        assert_eq!(xml.matches("<Principal id=\"Author\">").count(), 1);
        assert_eq!(xml.matches("<Actions Context=\"Author\">").count(), 1, "the actions run as that principal");
        assert!(xml.trim_end().ends_with("</Task>"));
    }

    #[test]
    fn a_task_turned_off_stays_off_unless_turned_on() {
        assert!(stays_on(None, false), "a new task is on");
        assert!(stays_on(Some(true), false));
        assert!(!stays_on(Some(false), false), "registered again, the person's off stays");
        assert!(stays_on(Some(false), true), "the switch turns it on");
        let off = task_xml(USER, Path::new(PROGRAM), "--sign-in", false);
        assert!(off.contains("    <Enabled>false</Enabled>\n    <ExecutionTimeLimit>"), "{off}");
        assert!(off.contains("<LogonTrigger>\n      <Enabled>true</Enabled>"), "the trigger itself stays on");
    }

    #[test]
    fn only_a_task_that_is_not_there_reads_as_absent() {
        let error = |code: windows::core::HRESULT| windows::core::Error::from_hresult(code);
        assert!(is_absent(&error(ERROR_FILE_NOT_FOUND.to_hresult())));
        assert!(is_absent(&error(ERROR_PATH_NOT_FOUND.to_hresult())));
        assert!(!is_absent(&error(E_ACCESSDENIED)), "a refusal is never an absence");
    }

    #[test]
    fn a_path_and_an_argument_are_escaped_and_read_back_whole() {
        let program = Path::new(r#"D:\Tom & Jerry's <Apps>\Hexway\hexway.exe"#);
        let xml = task_xml(USER, program, "--sign-in \"now\"", true);
        assert!(xml.contains(r"<WorkingDirectory>D:\Tom &amp; Jerry&apos;s &lt;Apps&gt;\Hexway</WorkingDirectory>"));
        assert!(!xml.contains("Tom & Jerry"), "nothing reserved is left bare");
        assert_eq!(element_text(&xml, "Command").as_deref(), Some(r#""D:\Tom & Jerry's <Apps>\Hexway\hexway.exe""#));
        assert_eq!(element_text(&xml, "Arguments").as_deref(), Some("--sign-in \"now\""));
        assert_eq!(element_text(&xml, "Missing"), None);
        assert_eq!(xml_unescaped(&xml_escaped("&amp; <&>")), "&amp; <&>", "an entity in the text stays");
    }

    #[test]
    fn the_task_is_named_for_its_account() {
        assert_eq!(task_name("Hexway sign-in", SID), "Hexway sign-in S-1-5-21-1-2-3-1001");
        let other = task_name("Hexway sign-in", "S-1-5-21-1-2-3-1002");
        assert_ne!(other, task_name("Hexway sign-in", SID), "each account has its own");
    }

    /// A scratch task, deleted when the test ends, even when an assertion
    /// fails.
    struct ScratchTask(SignInTask);

    impl Drop for ScratchTask {
        fn drop(&mut self) {
            let _ = self.0.delete();
        }
    }

    #[test]
    #[ignore = "registers a real logon task under a scratch name in this PC's Task Scheduler, then deletes it"]
    fn a_scratch_task_registers_reads_back_and_deletes() {
        let _apartment = ComApartment::enter_multithreaded();
        let sid = current_user_sid().expect("this account's SID");
        let user = account_name().expect("this account's name");
        let task = ScratchTask(SignInTask { name: task_name("HexwayTest sign-in", &sid), user: user.clone() });
        // A program that is not there: a task left behind starts nothing.
        let program = Path::new(r"C:\HexwayTest & Co\hexway.exe");
        task.0.delete().expect("a scratch task left before goes");
        assert_eq!(task.0.read(), Ok(None));
        task.0.write(program, "--sign-in", false).expect("registered");
        let entry = TaskEntry {
            command: r#""C:\HexwayTest & Co\hexway.exe""#.to_owned(),
            arguments: "--sign-in".to_owned(),
            enabled: true,
        };
        assert_eq!(task.0.read(), Ok(Some(entry.clone())));
        let (xml, _) = task.0.registered().expect("read").expect("there");
        for flag in ["<Priority>4</Priority>", "<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>", "IgnoreNew"] {
            assert!(xml.contains(flag), "{flag}\n{xml}");
        }
        assert!(!xml.contains("RestartOnFailure"), "{xml}");
        let trigger = xml.find("<LogonTrigger>").map(|at| &xml[at..]).expect("a logon trigger");
        let stored = element_text(trigger, "UserId").expect("the trigger's account");
        println!("the stored trigger's UserId: {stored} (written as {user})");
        task.0.write(program, "--sign-in", true).expect("registered again over itself");
        task.0.delete().expect("deleted");
        assert_eq!(task.0.read(), Ok(None));
        task.0.delete().expect("deleting twice is fine");
    }
}
