//! Where sized text lies once laid out: its caret places, one before each
//! cluster, so a caret never lands inside an emoji with its skin tone, a flag
//! or a letter with a combining accent; its lines, those a break ends and
//! those the wrap width ends; and the x of a caret on its line. The offsets
//! DirectWrite reads in UTF-16 are turned to and from characters here.

// -- Windows Imports --
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_CLUSTER_METRICS, DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS, DWRITE_TEXT_METRICS, IDWriteTextLayout,
};

// -- Crate Imports --
use super::Error;
use super::text::text_error;

/// A line as laid out, in characters: its first caret place, its last before
/// its break, and whether it wrapped, which leaves its end to the next line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LaidLine {
    pub start: usize,
    pub last: usize,
    pub wrapped: bool,
}

/// The UTF-16 offset of the character boundary `index` in `text`.
pub(super) fn utf16_offset(text: &str, index: usize) -> u32 {
    text.chars().take(index).map(|character| character.len_utf16() as u32).sum()
}

/// The character boundary at or after the UTF-16 offset `offset` in `text`.
pub(super) fn character_index(text: &str, offset: u32) -> usize {
    let mut reached = 0u32;
    text.chars().take_while(|character| {
        let before = reached;
        reached += character.len_utf16() as u32;
        before < offset
    })
    .count()
}

/// Whether `character` is a regional indicator: a flag is two of them.
fn regional(character: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&character)
}

/// The caret places of `layout`, which holds `text`, in characters: the
/// boundary before each cluster and the text's end, with a flag's two
/// regional indicators one cluster.
pub(super) fn cluster_places(layout: &IDWriteTextLayout, text: &str) -> Result<Vec<usize>, Error> {
    let units = text.encode_utf16().count();
    let (mut clusters, mut count) = (vec![DWRITE_CLUSTER_METRICS::default(); units.max(1)], 0u32);
    // SAFETY: a valid layout writes at most one cluster a UTF-16 unit into a slot that size.
    unsafe { layout.GetClusterMetrics(Some(&mut clusters), &mut count) }.map_err(text_error)?;
    clusters.truncate(count as usize);
    let mut ends = clusters
        .iter()
        .scan(0u32, |offset, cluster| {
            *offset += u32::from(cluster.length);
            Some(*offset)
        })
        .peekable();
    let characters: Vec<char> = text.chars().collect();
    let (mut places, mut reached, mut first_half) = (vec![0], 0u32, false);
    for (index, character) in characters.iter().enumerate() {
        reached += character.len_utf16() as u32;
        let mut ended = false;
        while ends.next_if(|end| *end <= reached).is_some() {
            ended = true;
        }
        // Windows draws a flag as two letters, two clusters, yet it is one.
        first_half = regional(*character) && !first_half;
        let splits_flag = first_half && characters.get(index + 1).copied().is_some_and(regional);
        if ended && !splits_flag {
            places.push(index + 1);
        }
    }
    let total = text.chars().count();
    if places.last() != Some(&total) {
        places.push(total);
    }
    Ok(places)
}

/// The caret place of `places` at or before the character boundary `index`.
pub(super) fn snapped(places: &[usize], index: usize) -> usize {
    places.get(places.partition_point(|place| *place <= index).saturating_sub(1)).copied().unwrap_or(0)
}

/// The lines of `layout`, which holds `text` with the caret places
/// `places`. A text ending in a break has an empty line after it.
pub(super) fn laid_lines(layout: &IDWriteTextLayout, text: &str, places: &[usize]) -> Result<Vec<LaidLine>, Error> {
    let mut metrics = DWRITE_TEXT_METRICS::default();
    // SAFETY: a valid layout writes its metrics into `metrics`.
    unsafe { layout.GetMetrics(&mut metrics) }.map_err(text_error)?;
    let (mut lines, mut count) = (vec![DWRITE_LINE_METRICS::default(); metrics.lineCount.max(1) as usize], 0u32);
    // SAFETY: a valid layout writes as many lines as it reported into a slot that size.
    unsafe { layout.GetLineMetrics(Some(&mut lines), &mut count) }.map_err(text_error)?;
    lines.truncate(count as usize);
    let (mut laid, mut offset) = (Vec::with_capacity(lines.len() + 1), 0u32);
    for (index, line) in lines.iter().enumerate() {
        let start = character_index(text, offset);
        offset += line.length;
        let end = character_index(text, offset - line.newlineLength);
        let wrapped = line.newlineLength == 0 && index + 1 < lines.len();
        // A wrapped line's last caret place is before its last cluster.
        let last = if wrapped { snapped(places, end.saturating_sub(1)).max(start) } else { end };
        laid.push(LaidLine { start, last, wrapped });
    }
    let total = text.chars().count();
    if laid.last().is_none_or(|line| line.last < total) {
        laid.push(LaidLine { start: total, last: total, wrapped: false });
    }
    Ok(laid)
}

/// The x of the caret before `index` on a line starting at `start`: the
/// trailing edge of the character before it, or the line's own start.
pub(super) fn caret_x(layout: &IDWriteTextLayout, text: &str, index: usize, start: usize) -> Result<f32, Error> {
    let (mut x, mut y, mut metrics) = (0.0f32, 0.0f32, DWRITE_HIT_TEST_METRICS::default());
    if index > start {
        // SAFETY: a valid layout writes the trailing edge of the character
        // before the caret, a UTF-16 offset inside its own text.
        unsafe { layout.HitTestTextPosition(utf16_offset(text, index - 1), true, &mut x, &mut y, &mut metrics) }.map_err(text_error)?;
    }
    Ok(x)
}
