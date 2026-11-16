//! The worker that reads a still for the clipboard: the PNG at a path (a
//! saved capture, or the image the history kept for a clipboard-only one) is
//! read once, into one buffer, and decoded at its own size from that buffer
//! on this thread, in the multithreaded apartment WIC wants, never on the UI
//! thread; the UI thread puts what comes back on the clipboard. A file past
//! `READ_MOST_BYTES`, one that is not a PNG, one that declares more than 64
//! megapixels, or one that cannot be read answers with nothing, which the
//! row says as a copy that failed. Each answer names the row it is for.

// -- Std Imports --
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

// -- Crate Imports --
use crate::app::request_worker::{OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes};
use crate::app::workers::WorkerSpawnError;
use crate::config::module_history::TEXT_KEPT_MOST_BYTES;
use crate::platform::{ImagePixels, decode_capture_whole};

const WORKER_NAME: &str = "modules-history-image-copy";
/// The largest file read for the clipboard.
const READ_MOST_BYTES: u64 = 64 * 1024 * 1024;

/// A still read for the clipboard: its pixels, and the PNG bytes of the file.
pub(in crate::app) struct StillRead {
    pub(in crate::app) pixels: ImagePixels,
    pub(in crate::app) png: Vec<u8>,
}

/// What a job reads: the PNG of a still, or the text a history entry kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum CopyJob {
    Still,
    Text,
}

/// What the worker read for a job.
pub(in crate::app) enum CopyRead {
    Still(StillRead),
    Text(String),
}

/// What the worker answered for the row under a key: what it read, or
/// nothing when it could not be read.
pub(in crate::app) type StillAnswer = (u64, Option<CopyRead>);

/// The running worker.
pub(in crate::app) struct StillReader {
    worker: RequestWorker<(u64, PathBuf, CopyJob)>,
    answers: OutcomeQueue<StillAnswer>,
}

impl StillReader {
    /// Start the worker; `notify` tells the UI thread an answer waits.
    pub(in crate::app) fn spawn(notify: impl Fn() + Send + 'static) -> Result<StillReader, WorkerSpawnError> {
        let answers = outcome_queue();
        let worker = RequestWorker::<(u64, PathBuf, CopyJob)>::spawn_multithreaded(
            WORKER_NAME,
            ServeOrder::InOrderPromptly,
            Arc::clone(&answers),
            notify,
            |(key, path, job), _| {
                let read = match job {
                    CopyJob::Still => read_still(&path).map(CopyRead::Still),
                    CopyJob::Text => read_text(&path).map(CopyRead::Text),
                };
                (key, read)
            },
        )?;
        Ok(StillReader { worker, answers })
    }

    /// Ask for what `job` reads at `path`, for the row under `key`. Returns
    /// false when the worker has stopped.
    pub(in crate::app) fn ask(&self, key: u64, path: PathBuf, job: CopyJob) -> bool {
        self.worker.request((key, path, job))
    }

    /// Every answer waiting, oldest first.
    pub(in crate::app) fn answers(&self) -> Vec<StillAnswer> {
        take_outcomes(&self.answers)
    }

    /// Ask the worker to stop at its next chance, without waiting.
    pub(in crate::app) fn signal_stop(&self) {
        self.worker.signal_stop();
    }

    /// Whether the worker's thread has ended, so no answer will come.
    pub(in crate::app) fn has_ended(&self) -> bool {
        self.worker.has_ended()
    }

    /// Wait for the worker until `deadline`. Returns whether it stopped.
    pub(in crate::app) fn finish_by(&mut self, deadline: Instant) -> bool {
        self.worker.finish_by(deadline)
    }
}

/// The still at `path`, read once and decoded whole.
fn read_still(path: &Path) -> Option<StillRead> {
    let png = read_capped(path, READ_MOST_BYTES)?;
    let pixels = decode_capture_whole(&png).ok()?;
    Some(StillRead { pixels, png })
}

/// The text kept at `path`: none when the file is gone, cannot be read, is
/// past the most a history keeps, or is not UTF-8.
fn read_text(path: &Path) -> Option<String> {
    let bytes = read_capped(path, TEXT_KEPT_MOST_BYTES as u64)?;
    String::from_utf8(bytes).ok()
}

/// The bytes of the file at `path`, none when it cannot be read or holds
/// more than `most`; a file that grows while it is read is cut at the cap
/// and refused the same way.
fn read_capped(path: &Path, most: u64) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::with_capacity(file.metadata().ok()?.len().min(most) as usize);
    file.take(most + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= most).then_some(bytes)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{read_capped, read_still, read_text};
    use crate::config::scratch::ScratchDirectory;
    use crate::platform::{ComApartment, ImagePixels, encode_image};

    #[test]
    fn a_file_is_read_whole_unless_it_is_past_the_cap_or_gone() {
        let scratch = ScratchDirectory::new("image_copy_read");
        let path = scratch.write("ten.bin", &[7u8; 10]);
        assert_eq!(read_capped(&path, 10), Some(vec![7u8; 10]), "exactly the cap");
        assert_eq!(read_capped(&path, 9), None, "one byte past it");
        assert_eq!(read_capped(&scratch.path.join("gone.bin"), 100), None);
        assert_eq!(read_capped(&scratch.path, 100), None, "a folder reads as nothing");
    }

    #[test]
    fn kept_text_is_read_whole_and_a_gone_odd_or_oversized_file_reads_as_nothing() {
        use crate::config::module_history::TEXT_KEPT_MOST_BYTES;
        let scratch = ScratchDirectory::new("image_copy_text");
        let words = scratch.write("kept.txt", "Total 1 420,00 \u{20ac}\r\nDue".as_bytes());
        assert_eq!(read_text(&words).as_deref(), Some("Total 1 420,00 \u{20ac}\r\nDue"));
        assert_eq!(read_text(&scratch.path.join("gone.txt")), None, "a missing file");
        assert_eq!(read_text(&scratch.write("odd.txt", &[0xff, 0xfe, 0x41])), None, "not UTF-8");
        assert_eq!(read_text(&scratch.write("big.txt", &vec![b'a'; TEXT_KEPT_MOST_BYTES + 1])), None, "past the cap");
        assert!(read_text(&scratch.write("edge.txt", &vec![b'a'; TEXT_KEPT_MOST_BYTES])).is_some(), "exactly the cap");
    }

    #[test]
    fn a_png_comes_back_with_its_own_bytes_and_anything_else_with_nothing() {
        let _apartment = ComApartment::enter_multithreaded();
        let scratch = ScratchDirectory::new("image_copy_still");
        let image = ImagePixels::new(8, 4, [1, 2, 3, 255].repeat(32)).expect("pixels");
        let png = encode_image(&image).expect("encoded");
        let path = scratch.write("still.png", &png);
        let still = read_still(&path).expect("read");
        assert_eq!((still.pixels.width(), still.pixels.height()), (8, 4));
        assert_eq!(still.png, png, "the file's bytes, as read");
        let text = scratch.write("text.png", b"just words");
        assert!(read_still(&text).is_none(), "not a PNG");
        assert!(read_still(&scratch.path.join("gone.png")).is_none(), "unreadable");
    }
}
