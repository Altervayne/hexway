//! A clipboard of the tests' own: Windows keeps one to each window station,
//! so a process moved to a private station can use the real calls and never
//! touch the person's clipboard. The move is for a whole process, so each such
//! test runs in a process of its own, started by the test that reports it.

// -- Std Imports --
use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant};

const PART: &str = "HEXWAY_CLIPBOARD_PART";
const NO_STATION: &str = "no private window station here";
const PARTS: &str = "platform::clipboard_watch::windows_tests::parts";

const LONGEST_PART: Duration = Duration::from_secs(120);
/// Long enough for every part to be stuck before this one.
const LONGEST_TURN: Duration = Duration::from_secs(1200);

const STATION_ACCESS: u32 = 0x37F;
const GENERIC_ALL: u32 = 0x1000_0000;
const NAME_OF_OBJECT: i32 = 2;

// Declared here: the bindings of these calls are behind a feature nothing
// but these tests would use.
#[link(name = "user32")]
unsafe extern "system" {
    fn CreateWindowStationW(name: *const u16, flags: u32, access: u32, security: *const u8) -> isize;
    fn SetProcessWindowStation(station: isize) -> i32;
    fn GetProcessWindowStation() -> isize;
    fn GetUserObjectInformationW(object: isize, index: i32, into: *mut u16, bytes: u32, needed: *mut u32) -> i32;
    fn CreateDesktopW(name: *const u16, device: *const u16, mode: *const u8, flags: u32, access: u32, security: *const u8) -> isize;
    fn SetThreadDesktop(desktop: isize) -> i32;
}

static DESKTOP: AtomicIsize = AtomicIsize::new(0);

/// Run the ignored test `part` of `windows_tests` in a process of its own and
/// fail as it fails. Without a private station nothing is checked, and the
/// test says so.
pub(super) fn run_apart(part: &str) {
    // Held here, so a part that has to be killed leaves the station free.
    let _turn = turn();
    let output = run_part(part, LONGEST_PART).unwrap_or_else(|| panic!("{part} was stuck, and is killed"));
    let said = String::from_utf8_lossy(&output.stdout);
    let whole = format!("{said}\n{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success() && said.contains("1 passed"), "{part}: {whole}");
    println!("{said}");
    if said.contains(NO_STATION) {
        println!("{NO_STATION}: {part} checked nothing");
    }
}

/// What `part` ran to, or `None` when it was killed after `limit`.
pub(super) fn run_part(part: &str, limit: Duration) -> Option<Output> {
    let program = std::env::current_exe().expect("this test's program");
    let mut running = Command::new(program)
        .args([&format!("{PARTS}::{part}"), "--exact", "--ignored", "--nocapture"])
        .env(PART, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the part starts");
    let deadline = Instant::now() + limit;
    // What a part prints fits in its pipes, so it never waits to be read.
    while running.try_wait().expect("the part's state").is_none() {
        if Instant::now() >= deadline {
            let _ = running.kill();
            let _ = running.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Some(running.wait_with_output().expect("what the part said"))
}

/// Wait until no other part runs, in any process: a station without a name is
/// one for all the processes of a logon session, its clipboard too.
fn turn() -> File {
    let path = std::env::temp_dir().join("hexway-clipboard-tests.lock");
    let deadline = Instant::now() + LONGEST_TURN;
    loop {
        // Shared with nobody, so a second open is refused until the first closes.
        match OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(&path) {
            Ok(turn) => return turn,
            Err(error) => assert!(Instant::now() < deadline, "no turn on the station: {error}"),
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Whether this process was started to run a part.
pub(super) fn is_part() -> bool {
    std::env::var_os(PART).is_some()
}

/// Move this process to a station of its own; false when it was not started
/// by `run_apart`, or no station can be made: then nothing may go on.
pub(super) fn enter() -> bool {
    if !is_part() {
        println!("started by the test that needs it; nothing to do by hand");
        return false;
    }
    let desktop_name: Vec<u16> = "clipboard-tests\0".encode_utf16().collect();
    // SAFETY: names that are null or null-terminated and outlive the calls;
    // the handles are kept for the life of this process.
    let desktop = unsafe {
        let station = CreateWindowStationW(std::ptr::null(), 0, STATION_ACCESS, std::ptr::null());
        if station == 0 || SetProcessWindowStation(station) == 0 {
            0
        } else {
            CreateDesktopW(desktop_name.as_ptr(), std::ptr::null(), std::ptr::null(), 0, GENERIC_ALL, std::ptr::null())
        }
    };
    if desktop == 0 {
        println!("{NO_STATION}: {}", std::io::Error::last_os_error());
        return false;
    }
    DESKTOP.store(desktop, Ordering::SeqCst);
    enter_thread();
    true
}

/// Move the calling thread, which has no window yet, to the station's desktop.
pub(super) fn enter_thread() {
    // SAFETY: a desktop of this process's station, never closed.
    assert!(unsafe { SetThreadDesktop(DESKTOP.load(Ordering::SeqCst)) } != 0, "the thread stays outside");
    assert_private();
}

/// Panic unless this process has a station of its own. Every use of the
/// clipboard in these tests goes through here first.
pub(super) fn assert_private() {
    let mut name = [0u16; 256];
    let mut needed = 0;
    // SAFETY: writes the station's name into the local, within its length.
    let read = unsafe {
        GetUserObjectInformationW(GetProcessWindowStation(), NAME_OF_OBJECT, name.as_mut_ptr(), size_of_val(&name) as u32, &mut needed)
    };
    let name = String::from_utf16_lossy(&name);
    let name = name.trim_end_matches('\0');
    assert!(read != 0 && !name.is_empty() && !name.eq_ignore_ascii_case("WinSta0"), "this is the person's own clipboard");
}
