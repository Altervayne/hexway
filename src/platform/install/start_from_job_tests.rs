//! A start from inside a job that lets no process leave it and ends its
//! members as it closes, made here with real processes: this test program
//! started again as the one that starts, held in the job, and as the one it
//! starts. This process stands in for Explorer.

// -- Std Imports --
use std::ffi::{OsString, c_void};
use std::io::Write;
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::core::BOOL;

// -- Crate Imports --
use super::process_end::wait_for_process_end;
use super::start_program::{StartRefused, start_or_from_shell};

// Declared here: the bindings of these calls are behind a feature nothing
// but this test would use.
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> HANDLE;
    fn SetInformationJobObject(job: HANDLE, class: i32, information: *const c_void, length: u32) -> BOOL;
    fn AssignProcessToJobObject(job: HANDLE, process: HANDLE) -> BOOL;
    fn IsProcessInJob(process: HANDLE, job: HANDLE, result: *mut BOOL) -> BOOL;
}

const EXTENDED_LIMIT_INFORMATION: i32 = 9;
const KILL_ON_JOB_CLOSE: u32 = 0x2000;

/// `JOBOBJECT_EXTENDED_LIMIT_INFORMATION`, all zero but its limit flags.
#[repr(C)]
#[derive(Default)]
struct ExtendedLimits {
    times: [i64; 2],
    flags: u32,
    working_set: [usize; 2],
    active_processes: u32,
    affinity: usize,
    classes: [u32; 2],
    counters: [u64; 6],
    memory: [usize; 4],
}

const FOLDER: &str = "HEXWAY_JOB_TEST_FOLDER";
const PARENT: &str = "HEXWAY_JOB_TEST_PARENT";
const PARTS: &str = "platform::install::start_from_job_tests";
const LONGEST: Duration = Duration::from_secs(60);

/// The job, which ends its members as it drops.
struct Job(HANDLE);

impl Job {
    fn that_lets_nothing_leave() -> Job {
        let limits = ExtendedLimits { flags: KILL_ON_JOB_CLOSE, ..ExtendedLimits::default() };
        // SAFETY: a job without a name, then a structure of the size given.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            assert!(!job.is_invalid());
            let size = size_of::<ExtendedLimits>() as u32;
            assert!(SetInformationJobObject(job, EXTENDED_LIMIT_INFORMATION, (&raw const limits).cast(), size).as_bool());
            Job(job)
        }
    }

    fn holds(&self, process: HANDLE) -> bool {
        let mut held = BOOL(0);
        // SAFETY: two open handles and an out value.
        assert!(unsafe { IsProcessInJob(process, self.0, &mut held) }.as_bool());
        held.as_bool()
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: the handle made above, closed once.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn part_arguments(part: &str) -> [OsString; 3] {
    [format!("{PARTS}::{part}").into(), "--exact".into(), "--nocapture".into()]
}

fn until(what: &str, mut holds: impl FnMut() -> bool) {
    let began = Instant::now();
    while !holds() {
        assert!(began.elapsed() < LONGEST, "{what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The process started, told to stop even when an assertion fails.
struct Started<'a> {
    folder: &'a Path,
}

impl Drop for Started<'_> {
    fn drop(&mut self) {
        let _ = std::fs::write(self.folder.join("stop"), b"");
    }
}

#[test]
fn a_program_started_from_a_job_that_lets_nothing_leave_lives_on_outside_it() {
    let folder = std::env::temp_dir().join(format!("hexway job start {}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("scratch");
    let job = Job::that_lets_nothing_leave();
    let mut starter = Command::new(std::env::current_exe().expect("this test"))
        .args(part_arguments("part_that_starts"))
        .env(FOLDER, &folder)
        .env(PARENT, std::process::id().to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("the starter");
    // SAFETY: a job and a process this test holds open.
    let held = unsafe { AssignProcessToJobObject(job.0, HANDLE(starter.as_raw_handle())) };
    assert!(held.as_bool() && job.holds(HANDLE(starter.as_raw_handle())));
    let started = Started { folder: &folder };
    // It starts nothing before it is in the job.
    starter.stdin.take().expect("piped").write_all(b"go\n").expect("told");
    assert!(starter.wait().expect("the starter's end").success(), "what the starter checks");
    let alive = folder.join("alive");
    until("the program started runs, in its folder, with its arguments", || alive.exists());
    let id: u32 = std::fs::read_to_string(folder.join("id")).expect("its id").parse().expect("a number");
    // SAFETY: opens a handle that only queries, closed below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) }.expect("it runs");
    let inside = job.holds(process);
    // SAFETY: the handle opened above, closed once.
    unsafe {
        let _ = CloseHandle(process);
    }
    assert!(!inside, "outside the job of the one that started it");
    drop(job);
    assert!(!wait_for_process_end(id, Duration::from_millis(500)), "the job's end does not end it");
    drop(started);
    assert!(wait_for_process_end(id, LONGEST));
    let _ = std::fs::remove_dir_all(&folder);
}

/// Started by the test above inside the job; does nothing in any other run.
#[test]
fn part_that_starts() {
    let (Some(folder), Some(parent)) = (std::env::var_os(FOLDER).map(PathBuf::from), std::env::var(PARENT).ok()) else {
        return;
    };
    let mut told = String::new();
    std::io::stdin().read_line(&mut told).expect("told once in the job");
    let program = std::env::current_exe().expect("this test");
    let arguments = part_arguments("part_that_is_started");
    let refused = start_or_from_shell(&program, &folder, &arguments, || None);
    assert_eq!(refused, Err(StartRefused::Breakaway(1168)), "the job refuses, and there is no Explorer");
    let id = start_or_from_shell(&program, &folder, &arguments, || parent.parse().ok()).expect("started");
    std::fs::write(folder.join("id"), id.to_string()).expect("written");
}

/// Started by the part above; does nothing in any other run.
#[test]
fn part_that_is_started() {
    if std::env::var_os(FOLDER).is_none() {
        return;
    }
    // By their names alone: it was started in the folder.
    std::fs::write("alive", b"").expect("written");
    let began = Instant::now();
    while !Path::new("stop").exists() && began.elapsed() < LONGEST {
        std::thread::sleep(Duration::from_millis(20));
    }
}
