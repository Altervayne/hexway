//! What each line of the icon trace says, as pure text: the header, one
//! line for each finished job, one for each milestone. A source is named only
//! by a short hash and the kind of drive it lies on, never by its path or its
//! app's name, so a trace can be sent without saying what is installed.

// -- Crate Imports --
use super::super::imagery_work::{ImageryResult, ImageryWork};
use crate::config::expand_environment_variables;
use crate::jump::JumpIcon;
use crate::platform::{DriveKind, IconPass, IconResult, IconSource, drive_kind};

/// 100 ns ticks in a millisecond.
const TICKS_PER_MS: u64 = 10_000;
/// A `FILETIME` counts from 1601; this many ticks lie between that and the
/// Unix epoch.
const UNIX_EPOCH_TICKS: u64 = 116_444_736_000_000_000;

/// Who asked for a job, as far as the UI thread can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Kind {
    /// An icon a bar draws: a pin or a window's button, which share keys.
    Bar,
    /// An icon Start's view or its first page asked for.
    StartTile,
    JumpList,
    /// Another app's window's own icon.
    WindowIcon,
    Tray,
    Overlay,
    ThumbButton,
    Picture,
    Account,
    Programs,
    Import,
    /// An icon asked for by a surface that is none of the above.
    Other,
}

impl Kind {
    pub(super) fn token(self) -> &'static str {
        match self {
            Kind::Bar => "bar",
            Kind::StartTile => "start-tile",
            Kind::JumpList => "jump-list",
            Kind::WindowIcon => "window-icon",
            Kind::Tray => "tray",
            Kind::Overlay => "overlay",
            Kind::ThumbButton => "thumb-button",
            Kind::Picture => "picture",
            Kind::Account => "account",
            Kind::Programs => "programs",
            Kind::Import => "import",
            Kind::Other => "other",
        }
    }
}

/// What a job's work says of itself, before anything is known of its asker.
pub(super) struct Described {
    pub(super) kind: Kind,
    pub(super) pass: Option<IconPass>,
    pub(super) pixels: u32,
    pub(super) source: Option<IconSource>,
}

/// `work` as the trace describes it.
pub(super) fn describe(work: &ImageryWork) -> Described {
    let (kind, pass, pixels, source) = match work {
        ImageryWork::Icon { source, pixels, pass, .. } => {
            let kind = if matches!(source, IconSource::Jump(_)) { Kind::JumpList } else { Kind::Other };
            (kind, Some(*pass), *pixels, Some(source.clone()))
        }
        ImageryWork::WindowIcon { pixels, .. } => (Kind::WindowIcon, None, *pixels, None),
        // No source: a thumbnail's file is not named.
        ImageryWork::Thumbnail { size, .. } => (Kind::Picture, None, size.0, None),
        ImageryWork::Picture { size, .. } | ImageryWork::AccountPicture { size } => (Kind::Picture, None, size.0, None),
        ImageryWork::Art { pixels, .. } => (Kind::Picture, None, *pixels, None),
        ImageryWork::TrayPicture { pixels, .. } => (Kind::Tray, None, *pixels, None),
        ImageryWork::OverlayPicture { pixels, .. } => (Kind::Overlay, None, *pixels, None),
        ImageryWork::ThumbPicture { pixels, .. } => (Kind::ThumbButton, None, *pixels, None),
        ImageryWork::Import { .. } => (Kind::Import, None, 0, None),
        ImageryWork::Account(_) => (Kind::Account, None, 0, None),
        ImageryWork::ReadPrograms { .. } | ImageryWork::ProbePaths { .. } | ImageryWork::LookAtFiles { .. }
        | ImageryWork::RateEndings { .. } => (Kind::Programs, None, 0, None),
    };
    Described { kind, pass, pixels, source }
}

/// The pass as a token; `rekey` marks a job asked for under a new key after
/// the installed apps landed.
pub(super) fn pass_token(pass: Option<IconPass>, rekey: bool) -> &'static str {
    match (pass, rekey) {
        (None, _) => "-",
        (Some(IconPass::Cached), false) => "cached",
        (Some(IconPass::Full), false) => "full",
        (Some(IconPass::Cached), true) => "rekey-cached",
        (Some(IconPass::Full), true) => "rekey-full",
    }
}

/// How a job ended, as a token: `ok`, `miss` (not in the shell's cache, so
/// asked for again in full), or `failed` (no icon, or the work was refused).
pub(super) fn result_token(result: &ImageryResult) -> &'static str {
    match result {
        ImageryResult::Pixels(IconResult::Pixels(_)) | ImageryResult::Account(_) | ImageryResult::ProgramsRead
        | ImageryResult::PathsProbed(_)
        | ImageryResult::FilesSeen(_)
        | ImageryResult::EndingsRated(_) => "ok",
        ImageryResult::Imported(Ok(_)) => "ok",
        ImageryResult::Pixels(IconResult::NotCached) => "miss",
        ImageryResult::Pixels(IconResult::Unavailable) | ImageryResult::Imported(Err(_)) => "failed",
    }
}

/// The short anonymous name of a source: a hash of its kind and its text in
/// lower case, folded to eight hex digits. The text is never kept.
pub(super) fn anonymous_id(kind: &str, text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in kind.bytes().chain(std::iter::once(0)).chain(text.to_lowercase().bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{:08x}", (hash ^ (hash >> 32)) as u32)
}

/// The anonymous id of `source`. Nothing on a drive is touched, so the UI
/// thread may ask.
pub(super) fn source_id(source: &IconSource) -> String {
    match source {
        IconSource::App(name) => anonymous_id("app", name),
        IconSource::Path(path) | IconSource::File(path) => anonymous_id("path", path.trim()),
        IconSource::Jump(JumpIcon::Location { path, index }) => anonymous_id("jump", &format!("{path}#{index}")),
        IconSource::Jump(JumpIcon::Item(bytes)) => anonymous_id("jump-item", &format!("{bytes:?}")),
    }
}

/// The id the trace names `work`'s source by, while it runs.
pub(in crate::app::state) fn traced_source(work: &ImageryWork) -> Option<String> {
    super::RECORDER.get()?;
    describe(work).source.as_ref().map(source_id)
}

/// The anonymous id of `source` and the kind of drive it lies on, as a
/// token: `local`, `network`, `missing`, `other` (removable, no letter),
/// `packaged` (an app of the Store's kind) or `unknown`.
pub(super) fn source_facts(source: &IconSource) -> (String, &'static str) {
    let on_drive = |path: &str| match drive_kind(&expand_environment_variables(path)) {
        DriveKind::Fixed => "local",
        DriveKind::Network => "network",
        DriveKind::Missing => "missing",
        DriveKind::Other => "other",
    };
    let drive = match source {
        IconSource::App(name) if name.contains('!') => "packaged",
        IconSource::App(name) => on_drive(name),
        IconSource::Path(path) | IconSource::File(path) => on_drive(path.trim()),
        IconSource::Jump(JumpIcon::Location { path, .. }) => on_drive(path),
        IconSource::Jump(JumpIcon::Item(_)) => "unknown",
    };
    (source_id(source), drive)
}

/// How old a process is, in milliseconds, when the system created it at
/// `created_ticks` (100 ns ticks since 1601) and it is `now_unix_ms` now;
/// zero when the creation time is unknown or later than now.
pub(super) fn process_age_ms(created_ticks: u64, now_unix_ms: u64) -> u64 {
    if created_ticks == 0 {
        return 0;
    }
    now_unix_ms.saturating_sub(created_ticks.saturating_sub(UNIX_EPOCH_TICKS) / TICKS_PER_MS)
}

/// The facts of one finished job, as the line says them.
pub(super) struct JobLine {
    pub(super) at_ms: u64,
    /// The worker that served it, by its thread's name.
    pub(super) lane: &'static str,
    /// How long it waited in the queue; none when no one stamped its ask.
    pub(super) wait_ms: Option<u64>,
    pub(super) call_ms: u64,
    pub(super) kind: Kind,
    pub(super) pass: &'static str,
    pub(super) result: &'static str,
    pub(super) drive: &'static str,
    pub(super) source: String,
    pub(super) pixels: u32,
    /// The queued jobs when it was asked for; none when unstamped.
    pub(super) depth: Option<usize>,
}

/// One line for a finished job:
/// `5230ms lane=imagery wait=4012ms call=187ms kind=bar pass=cached
/// result=miss drive=packaged src=9f3a01c2 px=24 depth=31`, all on one line.
pub(super) fn job_line(job: &JobLine) -> String {
    let or_dash = |value: Option<String>| value.unwrap_or_else(|| "-".to_owned());
    format!(
        "{}ms lane={} wait={} call={}ms kind={} pass={} result={} drive={} src={} px={} depth={}",
        job.at_ms,
        job.lane,
        or_dash(job.wait_ms.map(|wait| format!("{wait}ms"))),
        job.call_ms,
        job.kind.token(),
        job.pass,
        job.result,
        job.drive,
        job.source,
        job.pixels,
        or_dash(job.depth.map(|depth| depth.to_string())),
    )
}

/// A milestone's line: `at_ms` since the process started, its `name`, and
/// the `queued` jobs not yet served.
pub(super) fn milestone_line(at_ms: u64, name: &str, queued: usize) -> String {
    format!("{at_ms}ms milestone {name} queue={queued}")
}

/// A slow job's line: `at_ms` since the process started, the `lane` that
/// holds it, how long it has been out, and its source's id or `-`.
pub(super) fn slow_line(at_ms: u64, lane: &str, out_ms: u64, source: &str) -> String {
    format!("{at_ms}ms slow lane={lane} out={out_ms}ms src={source}")
}

/// The first line: the version, the local start time, whether the sign-in
/// task started this run, and the times since boot and since the process
/// was created when the trace began.
pub(super) fn header_line(version: &str, started: [u32; 6], sign_in: bool, boot_ms: u64, age_ms: u64) -> String {
    let [year, month, day, hour, minute, second] = started;
    format!(
        "hexway {version} icon trace; started {year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} local; \
         sign-in start {}; boot+{boot_ms}ms at trace start; process age {age_ms}ms at trace start",
        if sign_in { "yes" } else { "no" },
    )
}
