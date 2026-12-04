//! An export's sound: the source's, read a piece at a time from a seek to
//! the piece's start, cut to the kept runs as it comes and written after the
//! frame it reaches.

// -- Crate Imports --
use crate::platform::{SoundSource, Transcode, VideoEditFailure};
use crate::screen_tools::{PieceCut, SoundPiece};

/// The export's sound, as it is read and cut.
pub(super) struct SoundTrack {
    source: SoundSource,
    pieces: Vec<SoundPiece>,
    /// The piece read after the one being cut.
    next: usize,
    cut: Option<PieceCut>,
    packet: Vec<i16>,
}

impl SoundTrack {
    /// The sound of `source`, cut to `pieces`.
    pub(super) fn new(source: SoundSource, pieces: Vec<SoundPiece>) -> SoundTrack {
        SoundTrack { source, pieces, next: 0, cut: None, packet: Vec::new() }
    }

    /// Write the sound up to output time `until`, in 100-nanosecond units,
    /// or past it to the end of the packet that reaches it.
    pub(super) fn write_to(&mut self, transcode: &mut Transcode, until: i64) -> Result<(), VideoEditFailure> {
        loop {
            if self.cut.is_none_or(|cut| cut.is_done()) {
                let Some(&piece) = self.pieces.get(self.next) else {
                    return Ok(());
                };
                let (ms, from) = piece.seek_point();
                self.source.seek(ms)?;
                (self.next, self.cut) = (self.next + 1, Some(PieceCut::new(piece, from)));
            }
            let Some(cut) = self.cut.as_mut() else {
                return Ok(());
            };
            if cut.given_to() >= until {
                return Ok(());
            }
            self.packet.clear();
            if !self.source.ended() {
                self.source.read(&mut self.packet)?;
            }
            let block = if self.packet.is_empty() { cut.rest() } else { cut.take(&self.packet) };
            if let Some(block) = block {
                transcode.write_sound(block.time, block.length, &block.samples)?;
            }
        }
    }
}
