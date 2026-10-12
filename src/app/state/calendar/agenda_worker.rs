//! The `agenda` worker: the calendar files read, parsed and expanded off the
//! UI thread, newest request first. It keeps each slot's last read between
//! requests, so a file whose size and last write are as before is not read
//! again, and a new day or a new zone only expands what it holds. A slot
//! that is not ready says so on stderr once per state, by its number and
//! never by its path; a refused slot is read as empty (`agenda_slots`). A
//! month browsed past the usual window is expanded from what the slots hold,
//! kept apart and dropped with the next request that does not ask for it.
//! Zones come from Windows' own data, opened on this thread.

// -- Std Imports --
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::agenda_slots::{read_slot, resolve_slots, say, updated_day};
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue};
use crate::calendar::{
    CalendarFile, CivilDate, Fetched, FileIdentity, FileState, MergedAgenda, Window, ZoneProvider,
    fetch, identity_now,
};
use crate::config::{CALENDAR_FILE_SLOTS, CalendarPath};
use crate::error::Error;
use crate::platform::{SystemEvent, WindowsZones};

/// One request: the slots as the reader takes them, the day the agenda is
/// read around, and how many zone changes the application has seen.
pub(in crate::app) struct AgendaRequest {
    pub(in crate::app) generation: u64,
    pub(in crate::app) paths: [CalendarPath; CALENDAR_FILE_SLOTS],
    pub(in crate::app) today: CivilDate,
    pub(in crate::app) zone_epoch: u64,
    /// A browsed range past the usual window.
    pub(in crate::app) browse: Option<Window>,
    /// Hexway's own folders, where no calendar is read.
    pub(in crate::app) own_folders: Vec<PathBuf>,
}

/// Why a slot is not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Refusal {
    /// The same file as the slot at this place.
    SameAs(usize),
    OwnFolder,
    /// Not a full path on this PC once expanded.
    NotLocal,
}

/// What a slot came to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct SlotReport {
    /// `None` for a slot with no file to read.
    pub(in crate::app) state: Option<FileState>,
    /// The slot names a file it may not read.
    pub(in crate::app) refused: Option<Refusal>,
    /// The local day the file was last written.
    pub(in crate::app) updated: Option<CivilDate>,
    /// The events the last read left out.
    pub(in crate::app) left_out: u32,
}

/// The answer to one request.
pub(in crate::app) struct AgendaOutcome {
    pub(in crate::app) generation: u64,
    /// The slots the request named, as it named them.
    pub(in crate::app) paths: [CalendarPath; CALENDAR_FILE_SLOTS],
    pub(in crate::app) slots: [SlotReport; CALENDAR_FILE_SLOTS],
    pub(in crate::app) merged: MergedAgenda,
    /// The days `merged` covers.
    pub(in crate::app) window: Option<Window>,
    /// The browsed range asked for, and what it holds.
    pub(in crate::app) browse: Option<(Window, MergedAgenda)>,
}

/// The worker and the queue it answers through.
pub(in crate::app) struct AgendaWorker {
    pub(in crate::app) worker: RequestWorker<AgendaRequest>,
    pub(in crate::app) outcomes: OutcomeQueue<AgendaOutcome>,
}

/// Where the worker finds the files: the disk, or a stand-in.
pub(super) trait FileSource {
    fn identity(&self, path: &Path) -> Option<FileIdentity>;
    fn fetch(&self, path: &Path) -> Fetched;
    fn wait(&self, pause: Duration);
    /// The path as the disk resolves it, `None` when nothing is there.
    fn resolved(&self, path: &Path) -> Option<PathBuf>;
}

/// The files on disk.
struct Disk;

impl FileSource for Disk {
    fn identity(&self, path: &Path) -> Option<FileIdentity> {
        identity_now(path)
    }

    fn fetch(&self, path: &Path) -> Fetched {
        fetch(path)
    }

    fn wait(&self, pause: Duration) {
        std::thread::sleep(pause);
    }

    fn resolved(&self, path: &Path) -> Option<PathBuf> {
        std::fs::canonicalize(path).ok()
    }
}

/// One slot's last read, kept between requests.
#[derive(Default)]
pub(super) struct Slot {
    pub(super) path: Option<PathBuf>,
    pub(super) file: CalendarFile,
    pub(super) window: Option<Window>,
    pub(super) zone_epoch: u64,
    /// The last state said on stderr.
    pub(super) said: Option<Said>,
}

/// What stderr last said of a slot that is not ready.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Said {
    State(FileState),
    Refused(Refusal),
}

impl AppState {
    /// Start the agenda worker, unless it runs already.
    pub(in crate::app::state) fn ensure_agenda_worker(&mut self) -> Result<(), Error> {
        if self.workers.agenda.is_some() {
            return Ok(());
        }
        let outcomes = outcome_queue();
        let poster = self.host.handle().worker_poster();
        let mut slots: [Slot; CALENDAR_FILE_SLOTS] = Default::default();
        let worker = RequestWorker::spawn(
            "agenda",
            ServeOrder::NewestFirst,
            Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: the calendar could not be reported: {error}");
                }
            },
            move |request: AgendaRequest, _| serve(&mut slots, request, &Disk, &WindowsZones, &mut say),
        )
        .map_err(crate::app::Error::from)?;
        self.workers.agenda = Some(AgendaWorker { worker, outcomes });
        Ok(())
    }
}

/// Answer one request from the slots held, the files read from `source`,
/// each slot's change of trouble handed to `say`.
pub(super) fn serve(
    slots: &mut [Slot; CALENDAR_FILE_SLOTS],
    request: AgendaRequest,
    source: &dyn FileSource,
    zones: &dyn ZoneProvider,
    say: &mut dyn FnMut(usize, Said),
) -> AgendaOutcome {
    let window = Window::around(request.today);
    let mut reports = [SlotReport::default(); CALENDAR_FILE_SLOTS];
    let paths = request.paths.clone();
    let resolved = resolve_slots(&request.paths, &request.own_folders, source);
    for (index, (slot, path)) in slots.iter_mut().zip(resolved).enumerate() {
        let said = match path {
            CalendarPath::Read(path) => {
                if let Some(window) = window {
                    read_slot(slot, path, window, request.zone_epoch, source, zones);
                }
                reports[index] = SlotReport {
                    state: Some(slot.file.state),
                    refused: None,
                    updated: updated_day(&slot.file, zones),
                    left_out: slot.file.agenda.as_ref().map_or(0, |agenda| agenda.report.events_left_out()),
                };
                (!matches!(slot.file.state, FileState::Ready | FileState::Unread))
                    .then_some(Said::State(slot.file.state))
            }
            CalendarPath::Unset => {
                *slot = Slot::default();
                None
            }
            refused => {
                let refusal = match refused {
                    CalendarPath::SameAs(earlier) => Refusal::SameAs(earlier),
                    CalendarPath::HexwayFolder => Refusal::OwnFolder,
                    _ => Refusal::NotLocal,
                };
                *slot = Slot {
                    said: slot.said,
                    ..Slot::default()
                };
                reports[index].refused = Some(refusal);
                Some(Said::Refused(refusal))
            }
        };
        if said != slot.said {
            if let Some(said) = said {
                say(index + 1, said);
            }
            slot.said = said;
        }
    }
    let shown = |slot: &&Slot| matches!(slot.file.state, FileState::Ready | FileState::Stale);
    let agendas: Vec<_> = slots.iter().filter(shown).filter_map(|slot| slot.file.agenda.as_ref()).collect();
    let merged = MergedAgenda::merge(&agendas);
    let browse = request.browse.map(|range| {
        let expanded: Vec<_> = slots
            .iter()
            .filter(shown)
            .filter_map(|slot| slot.file.expand_over(zones, range, &Instant::now()))
            .collect();
        (range, MergedAgenda::merge(&expanded.iter().collect::<Vec<_>>()))
    });
    AgendaOutcome {
        generation: request.generation,
        paths,
        slots: reports,
        merged,
        window,
        browse,
    }
}
