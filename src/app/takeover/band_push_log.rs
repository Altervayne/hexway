//! What a bar pushed off its edge leaves for whoever reads it afterwards: one
//! block when a push is first found in a hold, and one line after each step,
//! on stderr and in `shell-bands.log` beside the restore record. Nothing is
//! written on a hold where no bar is pushed. The file is only appended to,
//! and starts over once it has grown past 64 KB. A write that fails is said
//! once on stderr, then ignored. The writes stay on the UI thread: a few
//! short lines to a local file, at most a few times a hold, do not warrant a
//! worker of their own.

// -- Std Imports --
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

// -- Crate Imports --
use super::band_check::BAND_LOOKS;
use super::band_push::Occupant;
use crate::config::DockEdge;
use crate::platform::{BandReading, ScreenRectangle, TaskbarRelease, TaskbarWindowFacts};

/// The log's file name, beside the restore record.
pub(in crate::app) const LOG_FILE_NAME: &str = "shell-bands.log";
/// The size past which the log starts over, in bytes.
pub(in crate::app) const LOG_CAP: u64 = 64 * 1024;

/// A bar on a pushed edge: its band as the shell sees it, and where its window
/// stands, without what reaches past the band.
#[derive(Clone, Debug)]
pub(in crate::app) struct BarBand {
    pub(in crate::app) reading: Option<BandReading>,
    pub(in crate::app) window: ScreenRectangle,
}

/// A pushed edge, with all that lies on its screen.
#[derive(Clone, Debug)]
pub(in crate::app) struct PushedEdge {
    pub(in crate::app) device: String,
    pub(in crate::app) monitor: ScreenRectangle,
    pub(in crate::app) work_area: ScreenRectangle,
    pub(in crate::app) dpi: u32,
    pub(in crate::app) edge: DockEdge,
    pub(in crate::app) push: i32,
    pub(in crate::app) occupant: Occupant,
    pub(in crate::app) bars: Vec<BarBand>,
    /// Every window of the Windows taskbar on that screen.
    pub(in crate::app) taskbars: Vec<TaskbarWindowFacts>,
    /// The holder of each edge's auto-hide slot on that screen.
    pub(in crate::app) holders: Vec<(DockEdge, String)>,
}

/// The block said when a push is first found in a hold.
#[derive(Clone, Debug)]
pub(in crate::app) struct PushReport {
    /// When, in seconds since 1970 UTC, and at which look.
    pub(in crate::app) at: i64,
    pub(in crate::app) look: usize,
    pub(in crate::app) build: Option<u32>,
    /// The auto-hide bits read now, found before the take, and applied.
    pub(in crate::app) live: Option<u32>,
    pub(in crate::app) before: u32,
    pub(in crate::app) applied: u32,
    /// How the last wait for the strips ended, when one ran.
    pub(in crate::app) release: Option<TaskbarRelease>,
    pub(in crate::app) edges: Vec<PushedEdge>,
}

/// The block's lines, each a line of the error stream.
pub(in crate::app) fn report_lines(report: &PushReport) -> Vec<String> {
    let (look, at) = (look_label(report.look), report.at);
    let mut lines = vec![
        format!("hexway: shell bands: a bar is pushed off its edge while the taskbar is held (look at {look}, unix time {at})"),
        format!(
            "hexway: shell bands:   windows build {}; auto-hide bits live {}, before {}, applied {}; strip wait {}",
            report.build.map_or_else(|| "unread".to_owned(), |build| build.to_string()),
            report.live.map_or_else(|| "unread".to_owned(), |bits| bits.to_string()),
            report.before,
            report.applied,
            release_text(report.release),
        ),
    ];
    for pushed in &report.edges {
        lines.push(format!(
            "hexway: shell bands:   screen {} {} work area {} dpi {}, {} edge pushed {} px: {}",
            pushed.device,
            rect_text(pushed.monitor),
            rect_text(pushed.work_area),
            pushed.dpi,
            edge_name(pushed.edge),
            pushed.push,
            occupant_text(pushed.occupant),
        ));
        for bar in &pushed.bars {
            lines.push(match bar.reading {
                Some(BandReading { desired, queried, granted, .. }) => format!(
                    "hexway: shell bands:     bar desired {} queried {} granted {} window {}",
                    rect_text(desired),
                    rect_text(queried),
                    granted.map_or_else(|| "none".to_owned(), rect_text),
                    rect_text(bar.window),
                ),
                None => format!("hexway: shell bands:     bar not an appbar, window {}", rect_text(bar.window)),
            });
        }
        for taskbar in &pushed.taskbars {
            lines.push(format!("hexway: shell bands:     taskbar {}", taskbar_text(taskbar)));
        }
        if pushed.taskbars.is_empty() {
            lines.push("hexway: shell bands:     no taskbar window on this screen".to_owned());
        }
        for (edge, named) in &pushed.holders {
            let edge = edge_name(*edge);
            lines.push(format!("hexway: shell bands:     auto-hide slot of the {edge} edge held by {named}"));
        }
    }
    lines
}

/// A look's time after the change, as said.
pub(in crate::app) fn look_label(look: usize) -> String {
    let milliseconds = BAND_LOOKS.get(look).map_or(0, |at| at.as_millis());
    if milliseconds % 1000 == 0 {
        format!("{} s", milliseconds / 1000)
    } else {
        format!("{}.{} s", milliseconds / 1000, milliseconds % 1000 / 100)
    }
}

/// A taskbar window as said: class, process, shown or hidden, rectangle,
/// reach.
pub(in crate::app) fn taskbar_text(taskbar: &TaskbarWindowFacts) -> String {
    let shown = if taskbar.visible { "shown" } else { "hidden" };
    format!("{} pid {} {shown} {} depth {}", taskbar.class, taskbar.process, rect_text(taskbar.rect), taskbar.depth)
}

pub(in crate::app) fn edge_name(edge: DockEdge) -> &'static str {
    match edge {
        DockEdge::Top => "top",
        DockEdge::Bottom => "bottom",
        DockEdge::Left => "left",
        DockEdge::Right => "right",
    }
}

/// What lies under a pushed edge's bars, as a token a reader can search for.
pub(in crate::app) fn occupant_text(occupant: Occupant) -> &'static str {
    match occupant {
        Occupant::HiddenTaskbar { .. } => "hidden-taskbar",
        Occupant::HiddenSlid => "hidden-slid",
        Occupant::ShownTaskbar => "shown-taskbar",
        Occupant::Unknown => "unknown",
    }
}

/// How the last wait for the strips ended, as a token and its time.
fn release_text(release: Option<TaskbarRelease>) -> String {
    match release {
        None => "not-run".to_owned(),
        Some(TaskbarRelease::NothingHeld) => "nothing-held".to_owned(),
        Some(TaskbarRelease::Released(waited)) => format!("released {} ms", waited.as_millis()),
        Some(TaskbarRelease::StillHeld(waited)) => format!("still-held {} ms", waited.as_millis()),
    }
}

fn rect_text(rect: ScreenRectangle) -> String {
    let ScreenRectangle { left, top, right, bottom } = rect;
    format!("({left}, {top}, {right}, {bottom})")
}

/// Append `text` to the file at `path`, starting it over first when it has
/// grown past `cap` bytes.
pub(in crate::app) fn append_capped(path: &Path, text: &str, cap: u64) -> std::io::Result<()> {
    let over = std::fs::metadata(path).is_ok_and(|metadata| metadata.len() > cap);
    let mut options = OpenOptions::new();
    options.create(true);
    if over {
        options.write(true).truncate(true);
    } else {
        options.append(true);
    }
    options.open(path)?.write_all(text.as_bytes())
}

/// The log's writer: every line to stderr, and to the file when it has a
/// place; a failed write is said once.
#[derive(Debug, Default)]
pub(in crate::app) struct BandsLog {
    failed: bool,
}

impl BandsLog {
    /// Say `lines`, and append them to the log at `path` when there is one.
    pub(in crate::app) fn write(&mut self, path: Option<&Path>, lines: &[String]) {
        let mut text = String::new();
        for line in lines {
            eprintln!("{line}");
            text.push_str(line);
            text.push_str("\r\n");
        }
        let Some(path) = path else {
            return;
        };
        if let Err(error) = append_capped(path, &text, LOG_CAP) {
            if !std::mem::replace(&mut self.failed, true) {
                eprintln!("hexway: the shell bands log could not be written: {error}");
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BandsLog, BarBand, LOG_CAP, PushReport, PushedEdge, append_capped, look_label, report_lines};
    use crate::app::takeover::band_push::Occupant;
    use crate::app::uninstall::scratch_harness::ScratchFolder;
    use crate::config::DockEdge;
    use crate::platform::{BandReading, ScreenRectangle, TaskbarRelease, TaskbarWindowFacts};
    use std::time::Duration;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    fn report() -> PushReport {
        let taskbar = TaskbarWindowFacts {
            window: 7,
            class: "Shell_SecondaryTrayWnd".to_owned(),
            process: 5140,
            visible: false,
            rect: rect(1920, 1032, 3840, 1080),
            edge: DockEdge::Bottom,
            depth: 48,
            work_depth: 96,
        };
        let reading = BandReading {
            edge: DockEdge::Bottom,
            desired: rect(1920, 1032, 3840, 1080),
            queried: rect(1920, 0, 3840, 1032),
            granted: Some(rect(1920, 984, 3840, 1032)),
        };
        PushReport {
            at: 1_763_300_000,
            look: 0,
            build: Some(26100),
            live: None,
            before: 0,
            applied: 1,
            release: Some(TaskbarRelease::Released(Duration::from_millis(150))),
            edges: vec![PushedEdge {
                device: "\\\\.\\DISPLAY2".to_owned(),
                monitor: rect(1920, 0, 3840, 1080),
                work_area: rect(1920, 0, 3840, 984),
                dpi: 120,
                edge: DockEdge::Bottom,
                push: 48,
                occupant: Occupant::HiddenTaskbar { window: 7, process: 5140 },
                bars: vec![BarBand { reading: Some(reading), window: rect(1920, 984, 3840, 1032) }],
                taskbars: vec![taskbar],
                holders: vec![(DockEdge::Bottom, "Shell_TrayWnd/explorer.exe".to_owned())],
            }],
        }
    }

    #[test]
    fn a_push_is_said_as_one_block_naming_everything_on_its_screen() {
        assert_eq!(
            report_lines(&report()),
            [
                "hexway: shell bands: a bar is pushed off its edge while the taskbar is held (look at 0.5 s, unix time 1763300000)",
                "hexway: shell bands:   windows build 26100; auto-hide bits live unread, before 0, applied 1; strip wait released 150 ms",
                "hexway: shell bands:   screen \\\\.\\DISPLAY2 (1920, 0, 3840, 1080) work area (1920, 0, 3840, 984) dpi 120, bottom edge \
                 pushed 48 px: hidden-taskbar",
                "hexway: shell bands:     bar desired (1920, 1032, 3840, 1080) queried (1920, 0, 3840, 1032) granted (1920, 984, 3840, \
                 1032) window (1920, 984, 3840, 1032)",
                "hexway: shell bands:     taskbar Shell_SecondaryTrayWnd pid 5140 hidden (1920, 1032, 3840, 1080) depth 48",
                "hexway: shell bands:     auto-hide slot of the bottom edge held by Shell_TrayWnd/explorer.exe",
            ]
        );
        assert_eq!([look_label(0), look_label(1), look_label(2), look_label(3)], ["0.5 s", "1.5 s", "3 s", "6 s"]);
    }

    #[test]
    fn the_log_is_appended_to_and_starts_over_past_its_cap() {
        let scratch = ScratchFolder::new("shell_bands_log");
        let path = scratch.path.join("shell-bands.log");
        append_capped(&path, "one\r\n", 8).expect("written");
        append_capped(&path, "two\r\n", 8).expect("appended");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "one\r\ntwo\r\n");
        append_capped(&path, "three\r\n", 8).expect("started over");
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "three\r\n", "10 bytes is past a cap of 8");
        assert_eq!(LOG_CAP, 64 * 1024);
        let mut log = BandsLog::default();
        log.write(Some(&path), &["hexway: shell bands: a step".to_owned()]);
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "three\r\nhexway: shell bands: a step\r\n");
        let unwritable = scratch.path.join("missing").join("shell-bands.log");
        log.write(Some(&unwritable), &["lost".to_owned()]);
        log.write(Some(&unwritable), &["lost again".to_owned()]);
        assert!(log.failed, "said once, then ignored");
    }
}
