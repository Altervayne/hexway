//! What the update's card says for each state: its title, what its line
//! shows, its text and its buttons.

// -- Crate Imports --
use super::facts::{Remedy, UpdateAct, UpdateFailure, UpdateWait};
use super::shown::CardShown;
use super::state::UpdateState;
use super::words::{
    CANCEL, DETAILS, DOWNLOAD_PAGE, LATER, SHOW_EDITOR, TRY_AGAIN, UPDATE, megabytes,
};
use crate::config::{UpdateNotice, card_extract};
use crate::locale::{Catalog, TemplateKey, TextKey};

const FOUND: TemplateKey<1> = TemplateKey::new("update.card.found", ["version"]);
const DOWNLOADING: TemplateKey<1> = TemplateKey::new("update.card.downloading", ["version"]);
const READY: TemplateKey<1> = TemplateKey::new("update.card.ready", ["version"]);
const WAITING: TemplateKey<1> = TemplateKey::new("update.card.waiting", ["version"]);
const NOT_DOWNLOADED: TemplateKey<1> = TemplateKey::new("update.card.not_downloaded", ["version"]);
const REFUSED: TemplateKey<1> = TemplateKey::new("update.card.refused", ["version"]);
const NOT_INSTALLED: TemplateKey<1> = TemplateKey::new("update.card.not_installed", ["version"]);
const METERED: TemplateKey<1> = TemplateKey::new("update.card.metered", ["size"]);
const PROGRESS: TemplateKey<2> = TemplateKey::new("update.card.progress", ["received", "total"]);
const GOES_AWAY: TextKey = TextKey::new("update.card.goes_away");
const STARTS_IN: TemplateKey<1> = TemplateKey::new("update.card.starts_in", ["seconds"]);
const CONNECTION: TemplateKey<1> = TemplateKey::new("update.failure.connection", ["running"]);
const NOT_FINISHED: TemplateKey<1> = TemplateKey::new("update.failure.not_finished", ["running"]);

/// The line from the version running to the new one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Road {
    /// Nothing done yet.
    Open,
    /// This share of it, 0 to 1.
    Filled(f32),
    /// Filled, and the new version with it.
    Arrived,
    /// Filled up to a stop before the new version.
    Stopped,
    Broken,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardBody {
    /// What the version brings, and the line a counted connection adds.
    News { bullets: Vec<String>, metered: Option<String> },
    /// Under the card's title.
    Text(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardButton {
    pub act: UpdateAct,
    pub label: String,
    /// The one the moment asks for.
    pub accent: bool,
}

/// The card's whole content.
#[derive(Clone, Debug, PartialEq)]
pub struct CardFace {
    /// Its title, which is its window's name too.
    pub title: String,
    /// The version running, and the new one.
    pub versions: (String, String),
    pub road: Road,
    pub body: CardBody,
    /// The seconds left, where the left button would be.
    pub count: Option<String>,
    pub left: Option<CardButton>,
    pub right: Vec<CardButton>,
}

/// The card for `shown`, about the version `state` offers.
pub fn card_face(state: &UpdateState, shown: CardShown, catalog: &Catalog) -> Option<CardFace> {
    let offer = state.offer()?;
    let running = state.running().to_string();
    let version = offer.version.to_string();
    let titled = |key: TemplateKey<1>| catalog.fill(key, [&version]);
    let button = |act, label: TextKey| CardButton { act, label: catalog.text(label).to_owned(), accent: false };
    let accent = |act, label| CardButton { accent: true, ..button(act, label) };
    let details = || button(UpdateAct::Details, DETAILS);
    let later = || button(UpdateAct::Later, LATER);
    let update = || accent(UpdateAct::Update, UPDATE);
    let mut face = CardFace {
        title: titled(FOUND),
        versions: (running.clone(), version.clone()),
        road: Road::Open,
        body: CardBody::Text(catalog.text(GOES_AWAY).to_owned()),
        count: None,
        left: Some(details()),
        right: vec![later(), update()],
    };
    match shown {
        CardShown::Found { metered } => face.body = news(offer, metered, catalog),
        CardShown::Downloading { received } => {
            let size = [megabytes(catalog, received), megabytes(catalog, offer.size)];
            face.title = titled(DOWNLOADING);
            face.road = Road::Filled(received as f32 / offer.size.max(1) as f32);
            face.body = CardBody::Text(catalog.fill(PROGRESS, [&size[0], &size[1]]));
            (face.left, face.right) = (None, vec![button(UpdateAct::Cancel, CANCEL)]);
        }
        CardShown::Ready { seconds } => {
            (face.title, face.road, face.left) = (titled(READY), Road::Arrived, None);
            face.count = Some(catalog.fill(STARTS_IN, [&seconds.to_string()]));
        }
        CardShown::Asking => (face.title, face.road) = (titled(READY), Road::Arrived),
        CardShown::Waiting(why) => {
            (face.title, face.road) = (titled(WAITING), Road::Stopped);
            face.body = CardBody::Text(catalog.text(wait_words(why)).to_owned());
            if why == UpdateWait::UnsavedEdit {
                face.left = Some(button(UpdateAct::ShowEditor, SHOW_EDITOR));
            }
            face.right = vec![later()];
        }
        CardShown::Failed(why) => {
            (face.title, face.road) = (titled(failure_title(why)), Road::Broken);
            face.body = CardBody::Text(failure_words(why, &running, catalog));
            let remedy = match why.remedy() {
                Remedy::TryAgain => accent(UpdateAct::TryAgain, TRY_AGAIN),
                Remedy::DownloadPage => accent(UpdateAct::DownloadPage, DOWNLOAD_PAGE),
            };
            (face.left, face.right) = (None, vec![later(), remedy]);
        }
    }
    Some(face)
}

/// The first things the version brings; one gives its line to what a counted
/// connection adds.
fn news(offer: &UpdateNotice, metered: bool, catalog: &Catalog) -> CardBody {
    let mut bullets = card_extract(&offer.notes);
    bullets.truncate(if metered { 2 } else { 3 });
    let metered = metered.then(|| catalog.fill(METERED, [&megabytes(catalog, offer.size)]));
    CardBody::News { bullets, metered }
}

fn wait_words(why: UpdateWait) -> TextKey {
    match why {
        UpdateWait::Recording => TextKey::new("update.wait.recording"),
        UpdateWait::UnsavedEdit => TextKey::new("update.wait.unsaved_edit"),
        UpdateWait::Export => TextKey::new("update.wait.export"),
        UpdateWait::Routine => TextKey::new("update.wait.routine"),
        UpdateWait::TaskbarTrial => TextKey::new("update.wait.trial"),
        UpdateWait::KeepOrRevert => TextKey::new("update.wait.keep_or_revert"),
        UpdateWait::Bluetooth => TextKey::new("update.wait.bluetooth"),
    }
}

fn failure_title(why: UpdateFailure) -> TemplateKey<1> {
    match why {
        UpdateFailure::NotSigned => REFUSED,
        UpdateFailure::SetupBlocked
        | UpdateFailure::SetupHeldBack
        | UpdateFailure::SetupGone
        | UpdateFailure::Administrator
        | UpdateFailure::NotFinished => NOT_INSTALLED,
        UpdateFailure::ConnectionLost
        | UpdateFailure::ProxyPassword
        | UpdateFailure::NoRoom
        | UpdateFailure::FolderClosed => NOT_DOWNLOADED,
    }
}

fn failure_words(why: UpdateFailure, running: &str, catalog: &Catalog) -> String {
    let plain = match why {
        UpdateFailure::ConnectionLost => return catalog.fill(CONNECTION, [running]),
        UpdateFailure::NotFinished => return catalog.fill(NOT_FINISHED, [running]),
        UpdateFailure::ProxyPassword => TextKey::new("update.failure.proxy"),
        UpdateFailure::NotSigned => TextKey::new("update.failure.not_signed"),
        UpdateFailure::NoRoom => TextKey::new("update.failure.no_room"),
        UpdateFailure::FolderClosed => TextKey::new("update.failure.folder"),
        UpdateFailure::SetupBlocked => TextKey::new("update.failure.blocked"),
        UpdateFailure::SetupHeldBack => TextKey::new("update.failure.held_back"),
        UpdateFailure::SetupGone => TextKey::new("update.failure.gone"),
        UpdateFailure::Administrator => TextKey::new("update.failure.administrator"),
    };
    catalog.text(plain).to_owned()
}
