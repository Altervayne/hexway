//! Where a recording's keyframes are, read from the file's own index. A
//! fragmented MP4 ends with a movie fragment random access box (`mfra`),
//! found from the small box closing the file (`mfro`); it lists, per track,
//! the time of every fragment's keyframe (`tfra`) in the track's time scale
//! (`mdhd`). The video track is the one the movie box (`moov`, before the
//! first fragment) names with a video handler (`hdlr` of `vide`). A file cut
//! short has no index, and no keyframe times come from here; its keyframes
//! are found by reading its samples instead. Every seek goes to one of these
//! times: Media Foundation's fragmented-MP4 source can end the stream when
//! a reader that has already sought is sent between keyframes. Read with
//! the standard library alone.

// -- Std Imports --
use std::io::{self, Read, Seek, SeekFrom};

/// The largest movie box read: one of ours holds a few hundred bytes.
const MOST_MOVIE_BOX: u64 = 1 << 24;
/// The largest index read: a day of 300 ms fragments in 64-bit entries.
const MOST_INDEX_BOX: u64 = 1 << 26;
/// Media Foundation's time units in a second.
const UNITS_PER_SECOND: i128 = 10_000_000;
/// The same units in a millisecond.
const UNITS_PER_MS: i64 = 10_000;

/// The video track: its id and its time units a second.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct VideoTrack {
    id: u32,
    scale: u32,
}

/// The keyframe times of the file `file` holds, in 100-nanosecond units,
/// ascending; none when the file has no index or the index names no
/// keyframe of its video track.
pub(in crate::platform) fn indexed_keyframes(file: &mut (impl Read + Seek)) -> io::Result<Option<Vec<i64>>> {
    let end = file.seek(SeekFrom::End(0))?;
    let Some(track) = movie_box(file, end)?.as_deref().and_then(video_track) else {
        return Ok(None);
    };
    let Some(index) = index_box(file, end)? else {
        return Ok(None);
    };
    let scale = i128::from(track.scale.max(1));
    let mut times: Vec<i64> =
        index_times(&index, track.id).into_iter().map(|time| (i128::from(time) * UNITS_PER_SECOND / scale) as i64).collect();
    times.sort_unstable();
    times.dedup();
    Ok((!times.is_empty()).then_some(times))
}

/// The last of `keyframes` (ascending) at or before `target`, else the
/// first; none when no keyframe is known.
pub(in crate::platform) fn keyframe_at_or_before(keyframes: &[i64], target: i64) -> Option<i64> {
    match keyframes.partition_point(|&keyframe| keyframe <= target) {
        0 => keyframes.first().copied(),
        after => Some(keyframes[after - 1]),
    }
}

/// Where a seek to `ms` goes, in 100-nanosecond units: the last instant of
/// that millisecond. A frame belongs to the millisecond its start falls in,
/// as a tick's time is cut to it, so the frame showing `ms` is the one
/// showing that instant.
pub(in crate::platform) fn seek_point(ms: u64) -> i64 {
    (ms as i64 + 1) * UNITS_PER_MS - 1
}

/// The body of the movie box, walking the top-level boxes from the start
/// up to the first fragment.
fn movie_box(file: &mut (impl Read + Seek), end: u64) -> io::Result<Option<Vec<u8>>> {
    let mut at = 0;
    while at + 8 <= end {
        file.seek(SeekFrom::Start(at))?;
        let mut head = [0u8; 8];
        file.read_exact(&mut head)?;
        let (mut size, kind) = (number(&head, 0, 4), [head[4], head[5], head[6], head[7]]);
        let mut header = 8;
        if size == 1 {
            let mut large = [0u8; 8];
            file.read_exact(&mut large)?;
            (size, header) = (number(&large, 0, 8), 16);
        } else if size == 0 {
            size = end - at;
        }
        if size < header || at + size > end || &kind == b"moof" {
            return Ok(None);
        }
        if &kind == b"moov" {
            if size - header > MOST_MOVIE_BOX {
                return Ok(None);
            }
            let mut body = vec![0u8; (size - header) as usize];
            file.read_exact(&mut body)?;
            return Ok(Some(body));
        }
        at += size;
    }
    Ok(None)
}

/// The body of the random access box the file's last 16 bytes point to.
fn index_box(file: &mut (impl Read + Seek), end: u64) -> io::Result<Option<Vec<u8>>> {
    if end < 16 {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(end - 16))?;
    let mut closing = [0u8; 16];
    file.read_exact(&mut closing)?;
    let size = number(&closing, 12, 4);
    if number(&closing, 0, 4) != 16 || &closing[4..8] != b"mfro" || size < 8 || size > end.min(MOST_INDEX_BOX) {
        return Ok(None);
    }
    file.seek(SeekFrom::Start(end - size))?;
    let mut whole = vec![0u8; size as usize];
    file.read_exact(&mut whole)?;
    let named = number(&whole, 0, 4) == size && &whole[4..8] == b"mfra";
    Ok(named.then(|| whole.split_off(8)))
}

/// The track the movie box names with a video handler.
fn video_track(movie: &[u8]) -> Option<VideoTrack> {
    children(movie).into_iter().filter(|(kind, _)| kind == b"trak").find_map(|(_, track)| {
        let (mut id, mut scale, mut video) = (None, None, false);
        for (kind, body) in children(track) {
            match &kind {
                b"tkhd" => id = Some(number(body, 4 + 2 * wide(body), 4) as u32),
                b"mdia" => {
                    for (kind, body) in children(body) {
                        match &kind {
                            b"mdhd" => scale = Some(number(body, 4 + 2 * wide(body), 4) as u32),
                            b"hdlr" => video = body.get(8..12) == Some(b"vide".as_slice()),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        video.then_some(VideoTrack { id: id?, scale: scale? })
    })
}

/// Every time the index's entries for track `id` name, in the track's
/// units. An entry cut off by the box's end is not read.
fn index_times(index: &[u8], id: u32) -> Vec<u64> {
    let mut times = Vec::new();
    for (_, body) in children(index).into_iter().filter(|(kind, body)| kind == b"tfra" && number(body, 4, 4) == u64::from(id)) {
        let step = wide(body);
        let sizes = number(body, 8, 4);
        let width = |shift: u64| ((sizes >> shift) & 3) as usize + 1;
        let entry = 2 * step + width(4) + width(2) + width(0);
        let count = number(body, 12, 4) as usize;
        for at in (0..count).map(|index| 16 + index * entry).take_while(|at| at + entry <= body.len()) {
            times.push(number(body, at, step));
        }
    }
    times
}

/// The boxes in `bytes`, each its kind and body; a box cut off by the end
/// ends the list.
fn children(bytes: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut found = Vec::new();
    let mut at = 0usize;
    while at + 8 <= bytes.len() {
        let (mut size, mut header) = (number(bytes, at, 4) as usize, 8);
        let kind = [bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]];
        if size == 1 {
            (size, header) = (usize::try_from(number(bytes, at + 8, 8)).unwrap_or(usize::MAX), 16);
        } else if size == 0 {
            size = bytes.len() - at;
        }
        if size < header || size > bytes.len() - at {
            break;
        }
        found.push((kind, &bytes[at + header..at + size]));
        at += size;
    }
    found
}

/// The width of a full box's 64-or-32-bit fields: 8 in version 1, else 4.
fn wide(body: &[u8]) -> usize {
    if body.first() == Some(&1) { 8 } else { 4 }
}

/// The big-endian number `width` bytes long at `at`; 0 past the end.
fn number(bytes: &[u8], at: usize, width: usize) -> u64 {
    bytes.get(at..at + width).map_or(0, |part| part.iter().fold(0, |value, &byte| (value << 8) | u64::from(byte)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{indexed_keyframes, keyframe_at_or_before};
    use std::io::Cursor;

    /// A box of `kind` around `body`.
    fn boxed(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut bytes = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        bytes.extend_from_slice(kind);
        bytes.extend_from_slice(body);
        bytes
    }

    /// A track of `id`, `handler` and `scale` units a second, its header
    /// boxes in version 0.
    fn track(id: u32, handler: &[u8; 4], scale: u32) -> Vec<u8> {
        let mut header = vec![0u8; 12];
        header.extend(id.to_be_bytes());
        header.extend([0u8; 68]);
        let mut media_header = vec![0u8; 12];
        media_header.extend(scale.to_be_bytes());
        media_header.extend([0u8; 8]);
        let mut handler_body = vec![0u8; 8];
        handler_body.extend_from_slice(handler);
        handler_body.extend([0u8; 13]);
        let media = [boxed(b"mdhd", &media_header), boxed(b"hdlr", &handler_body)].concat();
        boxed(b"trak", &[boxed(b"tkhd", &header), boxed(b"mdia", &media)].concat())
    }

    /// A version 1 index of `times` for track `id`, one-byte entry numbers.
    fn index(id: u32, times: &[u64]) -> Vec<u8> {
        let mut body = vec![1, 0, 0, 0];
        body.extend(id.to_be_bytes());
        body.extend(0u32.to_be_bytes());
        body.extend((times.len() as u32).to_be_bytes());
        for time in times {
            body.extend(time.to_be_bytes());
            body.extend(999u64.to_be_bytes());
            body.extend([1, 1, 1]);
        }
        boxed(b"tfra", &body)
    }

    /// A fragmented file: the movie box with an audio and a video track,
    /// one fragment, then, when `indexed`, the random access box and the
    /// box closing the file.
    fn file(indexed: bool) -> Vec<u8> {
        let movie = boxed(b"moov", &[track(2, b"soun", 48_000), track(1, b"vide", 90_000)].concat());
        let mut bytes = [boxed(b"ftyp", b"isom"), movie, boxed(b"moof", &[0; 24]), boxed(b"mdat", &[0; 40])].concat();
        if indexed {
            // The closing box is the index's last child and names the whole index's size.
            let entries = [index(2, &[0, 48_000]), index(1, &[90_000, 0, 27_000, 27_000])].concat();
            let mut closing = vec![0u8; 4];
            closing.extend(((entries.len() + 8 + 16) as u32).to_be_bytes());
            bytes.extend(boxed(b"mfra", &[entries, boxed(b"mfro", &closing)].concat()));
        }
        bytes
    }

    #[test]
    fn the_index_gives_the_video_track_s_keyframes_in_order_in_media_units() {
        let keyframes = indexed_keyframes(&mut Cursor::new(file(true))).expect("a read of memory");
        assert_eq!(keyframes, Some(vec![0, 3_000_000, 10_000_000]), "300 ms and 1 s at 90 kHz, sorted, once each");
    }

    #[test]
    fn a_file_cut_short_has_no_index() {
        assert_eq!(indexed_keyframes(&mut Cursor::new(file(false))).expect("a read of memory"), None);
        let mut cut = file(true);
        cut.truncate(cut.len() - 20);
        assert_eq!(indexed_keyframes(&mut Cursor::new(cut)).expect("a read of memory"), None, "the closing box is gone");
    }

    #[test]
    fn a_seek_goes_to_the_last_keyframe_at_or_before_its_point() {
        let keyframes = [0, 10, 20, 30];
        assert_eq!(keyframe_at_or_before(&keyframes, 25), Some(20));
        assert_eq!(keyframe_at_or_before(&keyframes, 20), Some(20), "a point on a keyframe goes to it");
        assert_eq!(keyframe_at_or_before(&keyframes, 99), Some(30));
        assert_eq!(keyframe_at_or_before(&[10, 20], 5), Some(10), "before every keyframe: the first");
        assert_eq!(keyframe_at_or_before(&[], 5), None);
    }

    #[test]
    fn a_file_with_no_video_track_names_no_keyframe() {
        let movie = boxed(b"moov", &track(2, b"soun", 48_000));
        let bytes = [boxed(b"ftyp", b"isom"), movie].concat();
        assert_eq!(indexed_keyframes(&mut Cursor::new(bytes)).expect("a read of memory"), None);
    }
}
