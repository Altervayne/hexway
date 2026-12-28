//! The update worker over a scratch folder: an answer, a file and a start of
//! the test's own, a signature that is the hash of the words, and everything
//! asked for written down.

// -- Std Imports --
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

// -- Crate Imports --
use super::reach::Reach;
use super::{DownloadLink, Places, UpdateOutcome, UpdateRequest, Updater};
use crate::app::uninstall::scratch_harness::ScratchFolder;
use crate::config::{UPDATE_SIGNATURE_BYTES, UpdateNotice, UpdateUnderWay, UpdateVersion, load_update_record, signed_update};
use crate::platform::{ConnectionNow, StartRefused, WebGetError};
use crate::sha256::sha256;
use crate::ui::{CheckFailure, UpdateFailure};

/// What the test's network and Windows answer, and what they were asked.
struct Answers {
    connection: Cell<Option<ConnectionNow>>,
    small: RefCell<Result<Vec<u8>, WebGetError>>,
    file: RefCell<Result<Vec<u8>, WebGetError>>,
    start: Cell<Result<u32, StartRefused>>,
    elevated: Cell<bool>,
    setup_runs: Cell<bool>,
    asked: RefCell<Vec<String>>,
    started: RefCell<Vec<(PathBuf, Option<UpdateUnderWay>)>>,
}

pub(super) struct Bench {
    /// Before the scratch folder: what it holds is let go first.
    pub(super) updater: Updater,
    answers: Rc<Answers>,
    update: PathBuf,
    record: PathBuf,
    scratch: ScratchFolder,
}

pub(super) fn version(text: &str) -> UpdateVersion {
    UpdateVersion::parse(text).expect("a version")
}

/// The release of `named` whose Setup is `setup`.
pub(super) fn notice(serial: u64, named: &str, setup: &[u8]) -> UpdateNotice {
    UpdateNotice {
        serial,
        version: version(named),
        date: "2026-12-20".to_owned(),
        size: setup.len() as u64,
        sha256: sha256(setup),
        notes: "Something new.".to_owned(),
    }
}

/// `notice` as the harness signs it.
pub(super) fn words(notice: &UpdateNotice) -> Vec<u8> {
    let body = notice.body();
    signed_update(&signature(&body), &body)
}

fn signature(body: &[u8]) -> [u8; UPDATE_SIGNATURE_BYTES] {
    let mut signature = [0; UPDATE_SIGNATURE_BYTES];
    signature[..32].copy_from_slice(&sha256(body));
    signature
}

impl Bench {
    /// A worker of the `running` version over a scratch folder.
    pub(super) fn new(name: &str, running: &str) -> Bench {
        let scratch = ScratchFolder::new(&format!("update_{name}"));
        let [update, install] = [scratch.path.join("data").join("update"), scratch.path.join("install")];
        std::fs::create_dir_all(&install).expect("scratch");
        let record = scratch.path.join("data").join("update.ini");
        let answers = Rc::new(Answers {
            connection: Cell::new(Some(ConnectionNow { internet: true, metered: false })),
            small: RefCell::new(Err(WebGetError::NoNetwork(0))),
            file: RefCell::new(Err(WebGetError::NoNetwork(0))),
            start: Cell::new(Err(StartRefused::Missing(2))),
            elevated: Cell::new(false),
            setup_runs: Cell::new(false),
            asked: RefCell::default(),
            started: RefCell::default(),
        });
        let places = Places { record: Some(record.clone()), update: Some(update.clone()), install: Some(install) };
        let updater = Updater::new(reach(&answers, &record), places, version(running));
        Bench { updater, answers, update, record, scratch }
    }

    pub(super) fn update(&self) -> &Path {
        &self.update
    }

    pub(super) fn record(&self) -> Option<&Path> {
        Some(&self.record)
    }

    pub(super) fn connection(&self, connection: Option<ConnectionNow>) {
        self.answers.connection.set(connection);
    }

    pub(super) fn answer(&self, small: Result<Vec<u8>, WebGetError>) {
        *self.answers.small.borrow_mut() = small;
    }

    pub(super) fn file(&self, file: Result<Vec<u8>, WebGetError>) {
        *self.answers.file.borrow_mut() = file;
    }

    pub(super) fn start(&self, start: Result<u32, StartRefused>) {
        self.answers.start.set(start);
    }

    pub(super) fn elevated(&self, elevated: bool) {
        self.answers.elevated.set(elevated);
    }

    pub(super) fn setup_runs(&self, runs: bool) {
        self.answers.setup_runs.set(runs);
    }

    pub(super) fn asked(&self) -> Vec<String> {
        self.answers.asked.borrow().clone()
    }

    /// Each program started, and the update written down by then.
    pub(super) fn started(&self) -> Vec<(PathBuf, Option<UpdateUnderWay>)> {
        self.answers.started.borrow().clone()
    }

    pub(super) fn ask(&mut self) -> Result<Option<UpdateNotice>, CheckFailure> {
        self.updater.ask(&AtomicBool::new(false), SystemTime::now())
    }

    pub(super) fn download(&mut self, notice: &UpdateNotice) -> Option<Result<(), UpdateFailure>> {
        self.download_with(notice, &DownloadLink::default())
    }

    pub(super) fn download_with(&mut self, notice: &UpdateNotice, link: &DownloadLink) -> Option<Result<(), UpdateFailure>> {
        self.updater.download(notice, link, &AtomicBool::new(false), &|| {})
    }

    pub(super) fn serve(&mut self, request: UpdateRequest) -> UpdateOutcome {
        self.updater.serve(request, &AtomicBool::new(false), &|| {})
    }

    /// Put a link where the update's folder goes; the folder it leads to.
    pub(super) fn link_the_update_folder(&self) -> PathBuf {
        let outside = self.scratch.path.join("outside");
        std::fs::create_dir(&outside).expect("scratch");
        let _ = std::fs::remove_dir(&self.update);
        std::fs::create_dir_all(self.update.parent().expect("nested")).expect("scratch");
        self.scratch.junction(&self.update, &outside);
        outside
    }
}

fn reach(answers: &Rc<Answers>, record: &Path) -> Reach {
    let given = || Rc::clone(answers);
    let (connection, small, file, elevated, setup_runs, start) = (given(), given(), given(), given(), given(), given());
    let record = record.to_path_buf();
    Reach {
        source: "https://test".to_owned(),
        connection: Box::new(move || connection.connection.get()),
        small: Box::new(move |address, halt| {
            small.asked.borrow_mut().push(address.to_owned());
            if halt() {
                return Err(WebGetError::Stopped);
            }
            small.small.borrow().clone()
        }),
        file: Box::new(move |address, path, _, received, halt| {
            file.asked.borrow_mut().push(address.to_owned());
            if halt() {
                return Err(WebGetError::Stopped);
            }
            let bytes = file.file.borrow().clone()?;
            std::fs::write(path, &bytes).expect("scratch");
            received.store(bytes.len() as u64, Ordering::Relaxed);
            Ok(())
        }),
        signed: Box::new(|body, given| *given == signature(body)),
        elevated: Box::new(move || elevated.elevated.get()),
        setup_runs: Box::new(move || setup_runs.setup_runs.get()),
        start: Box::new(move |setup, _| {
            let started = start.start.get();
            if started.is_ok() {
                let under_way = load_update_record(Some(&record)).under_way;
                start.started.borrow_mut().push((setup.to_path_buf(), under_way));
            }
            started
        }),
    }
}
