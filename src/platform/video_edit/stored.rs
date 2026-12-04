//! A recording's video stream as the file stores it: the bytes its samples
//! take, how many there are and the time they span. An export's bit rate
//! is worked out from what the source really spends, which the stream's
//! declared average does not say: a recording declares the rate its encoder
//! was told, not the one it reached.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::reader::{self, Output};
use super::{VideoEditFailure, VideoEditStep, failed_at};

/// Media Foundation's time unit, 100 nanoseconds, in a second.
const UNITS_PER_SECOND: f64 = 10_000_000.0;

/// What a video stream stores.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StoredVideo {
    pub bytes: u64,
    pub frames: u64,
    /// From the first sample's start to the last one's end, in
    /// 100-nanosecond units.
    pub span: i64,
}

impl StoredVideo {
    /// The bits the stream spends a second; none for a stream with no time.
    pub fn bits_per_second(&self) -> Option<f64> {
        (self.span > 0).then(|| self.bytes as f64 * 8.0 * UNITS_PER_SECOND / self.span as f64)
    }
}

/// Read the video stream of the file at `path` as stored, sample by sample.
pub fn stored_video(path: &Path) -> Result<StoredVideo, VideoEditFailure> {
    let failed = || failed_at(VideoEditStep::Open);
    let (samples, _) = reader::open(path, None, Output::Compressed).map_err(failed())?;
    let (mut stored, mut first, mut end) = (StoredVideo { bytes: 0, frames: 0, span: 0 }, None, 0);
    while let Some(frame) = reader::next(&samples).map_err(failed_at(VideoEditStep::Read))? {
        // SAFETY: a value read from the live sample just given.
        stored.bytes += u64::from(unsafe { frame.sample.GetTotalLength() }.map_err(failed())?);
        stored.frames += 1;
        first.get_or_insert(frame.time);
        end = end.max(frame.time + frame.duration);
    }
    stored.span = end - first.unwrap_or(end);
    Ok(stored)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::StoredVideo;

    #[test]
    fn the_rate_is_the_bytes_over_the_span_and_none_without_time() {
        let second = StoredVideo { bytes: 1_000_000, frames: 30, span: 10_000_000 };
        assert_eq!(second.bits_per_second(), Some(8_000_000.0));
        let half = StoredVideo { span: 5_000_000, ..second };
        assert_eq!(half.bits_per_second(), Some(16_000_000.0));
        assert_eq!(StoredVideo { span: 0, ..second }.bits_per_second(), None);
    }
}
