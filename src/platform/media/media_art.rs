//! A session's art, read as the bytes the player gave: the thumbnail's
//! stream opened and read whole, each step waited for with a limit, and
//! refused above a size cap before a byte is read. The bytes are decoded
//! elsewhere, for the box they fill; nothing is stored.

// -- Std Imports --
use std::sync::Arc;

// -- Windows Imports --
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};

// -- Crate Imports --
use super::super::bounded_wait::{CALL_LIMIT, finished_within};

/// The largest art read.
const ART_LIMIT: u64 = 4 * 1024 * 1024;

/// The art behind `reference`, or `None` when there is none, it is too
/// large, or the player did not answer in time.
pub(super) fn read_art(reference: &IRandomAccessStreamReference) -> Option<Arc<[u8]>> {
    let opening = reference.OpenReadAsync().ok()?;
    let opened = finished_within(CALL_LIMIT, |done| {
        opening.when(move |_| {
            let _ = done.send(());
        })
    });
    if !opened {
        return None;
    }
    let stream = opening.GetResults().ok()?;
    let size = stream.Size().ok()?;
    if size == 0 || size > ART_LIMIT {
        return None;
    }
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).ok()?).ok()?;
    let loading = reader.LoadAsync(size as u32).ok()?;
    let loaded = finished_within(CALL_LIMIT, |done| {
        loading.when(move |_| {
            let _ = done.send(());
        })
    });
    if !loaded {
        return None;
    }
    let count = loading.GetResults().ok()? as usize;
    let mut bytes = vec![0u8; count.min(size as usize)];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(bytes.into())
}
