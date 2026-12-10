//! The pixelated regions an export lays over its frames. The picture is cut
//! into square cells on a grid that starts at its top-left corner, and over
//! every frame of a region's stretch each cell the region touches shows the
//! rounded mean of that frame's own pixels under the whole cell, as the
//! editor's mosaic does over a still: computed per frame, never a snapshot.
//! The cells' stretch of the picture is copied out of the decoder's texture,
//! placed in the decoded picture, into a staging texture and read back (a
//! region's worth, never the frame); the means are written into the frame's
//! own cropped texture before its plate is drawn, so a mark over the region
//! stays over it. Every call runs inside the device's multithread lock, as
//! the plates' drawing does.

// -- Windows Imports --
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, ID3D11Multithread,
    ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::core::Interface;

// -- Crate Imports --
use super::{VideoEditFailure, VideoEditStep, failed_at, refused_at};
use crate::platform::recording::{DeviceLock, RecordingDevice};

/// A pixelated region of an export: over every frame whose output time falls
/// from `start` up to `end`, in 100-nanosecond units, the part of the
/// picture `area` covers (left, top, width and height, in its pixels) shows
/// cells of `block` pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportMosaic {
    pub start: i64,
    pub end: i64,
    pub area: [u32; 4],
    pub block: u32,
}

/// The regions of an export and what reads their cells back.
pub(super) struct MosaicPass {
    mosaics: Vec<ExportMosaic>,
    /// One staging texture for each size of cell stretch read, kept.
    staging: Vec<((u32, u32), ID3D11Texture2D)>,
    /// The cell stretch read back, rows tight.
    pixels: Vec<u8>,
    lock: ID3D11Multithread,
}

impl MosaicPass {
    /// The `mosaics` on `device`; none when there are none.
    pub(super) fn new(device: &RecordingDevice, mosaics: &[ExportMosaic]) -> Result<Option<MosaicPass>, VideoEditFailure> {
        if mosaics.is_empty() {
            return Ok(None);
        }
        let lock: ID3D11Multithread = device.device.cast().map_err(failed_at(VideoEditStep::Plates))?;
        Ok(Some(MosaicPass { mosaics: mosaics.to_vec(), staging: Vec::new(), pixels: Vec::new(), lock }))
    }

    /// Pixelate the regions over output `time` into `cropped`, which holds
    /// the picture's `crop` (left, top, width and height), reading the
    /// decoded frame: subresource `index` of `texture`, whose picture lies
    /// at `picture` in it.
    pub(super) fn draw(
        &mut self,
        device: &RecordingDevice,
        (texture, index, picture): (&ID3D11Texture2D, u32, [u32; 4]),
        (cropped, crop): (&ID3D11Texture2D, [u32; 4]),
        time: i64,
    ) -> Result<(), VideoEditFailure> {
        let shown: Vec<ExportMosaic> = self.mosaics.iter().filter(|mosaic| mosaic.start <= time && time < mosaic.end).copied().collect();
        for mosaic in shown {
            let size = (picture[2], picture[3]);
            let (Some(written), Some(reach)) = (overlap(mosaic.area, crop), cell_reach(mosaic.area, mosaic.block, size)) else {
                continue;
            };
            let staging = self.staging_of(device, (reach[2], reach[3]))?;
            let _held = DeviceLock::enter(&self.lock);
            let (left, top) = (picture[0] + reach[0], picture[1] + reach[1]);
            let region = D3D11_BOX { left, top, front: 0, right: left + reach[2], bottom: top + reach[3], back: 1 };
            // SAFETY: two live textures of one format on the export's device,
            // under its lock; the region lies inside the decoded picture, the
            // staging texture is the region's size.
            unsafe { device.context.CopySubresourceRegion(&staging, 0, 0, 0, 0, texture, index, Some(&region)) };
            read_back(device, &staging, (reach[2], reach[3]), &mut self.pixels)?;
            let pitch = reach[2] as usize * 4;
            ExportMosaic { area: written, ..mosaic }.pixelate(&mut self.pixels, pitch, reach);
            let [left, top, width, height] = written;
            let target = D3D11_BOX { left: left - crop[0], top: top - crop[1], front: 0, right: left - crop[0] + width, bottom: top - crop[1] + height, back: 1 };
            let first = (top - reach[1]) as usize * pitch + (left - reach[0]) as usize * 4;
            // SAFETY: `height` rows of `width` pixels from `first`, `pitch`
            // bytes apart, all inside the buffer read back; the box lies
            // inside the cropped texture, which nothing reads until it is
            // written; under the device's lock.
            unsafe { device.context.UpdateSubresource(cropped, 0, Some(&target), self.pixels[first..].as_ptr().cast(), pitch as u32, 0) };
        }
        Ok(())
    }

    /// The staging texture for a stretch `size` large, made the first time.
    fn staging_of(&mut self, device: &RecordingDevice, size: (u32, u32)) -> Result<ID3D11Texture2D, VideoEditFailure> {
        if let Some((_, texture)) = self.staging.iter().find(|(made, _)| *made == size) {
            return Ok(texture.clone());
        }
        let description = D3D11_TEXTURE2D_DESC {
            Width: size.0,
            Height: size.1,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut texture: Option<ID3D11Texture2D> = None;
        // SAFETY: a valid description and out-param; no initial data.
        unsafe { device.device.CreateTexture2D(&description, None, Some(&mut texture)) }.map_err(failed_at(VideoEditStep::Plates))?;
        let texture = texture.ok_or(refused_at(VideoEditStep::Plates))?;
        self.staging.push((size, texture.clone()));
        Ok(texture)
    }
}

/// The pixels of `staging`, `width` by `height`, into `pixels`, rows tight.
fn read_back(device: &RecordingDevice, staging: &ID3D11Texture2D, (width, height): (u32, u32), pixels: &mut Vec<u8>) -> Result<(), VideoEditFailure> {
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    // SAFETY: a staging texture made for reading, mapped once and unmapped
    // below; the map waits for the copy into it.
    unsafe { device.context.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }.map_err(failed_at(VideoEditStep::Plates))?;
    let (row, pitch) = (width as usize * 4, mapped.RowPitch as usize);
    pixels.clear();
    if !mapped.pData.is_null() && pitch >= row {
        // SAFETY: the mapping holds `height` rows `pitch` bytes apart, each
        // with `row` bytes of pixels, alive until the unmap below.
        let source = unsafe { std::slice::from_raw_parts(mapped.pData as *const u8, pitch * (height as usize - 1) + row) };
        (0..height as usize).for_each(|line| pixels.extend_from_slice(&source[line * pitch..line * pitch + row]));
    }
    // SAFETY: the mapping made above.
    unsafe { device.context.Unmap(staging, 0) };
    if pixels.len() == row * height as usize { Ok(()) } else { Err(refused_at(VideoEditStep::Plates)) }
}

/// The part `area` and `other` share, both left, top, width and height.
fn overlap(area: [u32; 4], other: [u32; 4]) -> Option<[u32; 4]> {
    let (left, top) = (area[0].max(other[0]), area[1].max(other[1]));
    let far = |start: u32, size: u32| start.saturating_add(size);
    let (right, bottom) = (far(area[0], area[2]).min(far(other[0], other[2])), far(area[1], area[3]).min(far(other[1], other[3])));
    (right > left && bottom > top).then(|| [left, top, right - left, bottom - top])
}

/// The stretch of a picture `width` by `height` the cells of `block` pixels
/// that `area` touches cover: from the grid line at or before its corner to
/// the one at or after its far edge, held to the picture. None when the
/// area lies off the picture or the block has no size.
pub(super) fn cell_reach(area: [u32; 4], block: u32, (width, height): (u32, u32)) -> Option<[u32; 4]> {
    let [left, top, right, bottom] = overlap(area, [0, 0, width, height]).map(|[left, top, across, down]| [left, top, left + across, top + down])?;
    if block == 0 {
        return None;
    }
    let (from_x, from_y) = (left / block * block, top / block * block);
    let to_x = right.div_ceil(block).saturating_mul(block).min(width);
    let to_y = bottom.div_ceil(block).saturating_mul(block).min(height);
    Some([from_x, from_y, to_x - from_x, to_y - from_y])
}

impl ExportMosaic {
    /// Pixelate `pixels`, BGRA rows `pitch` bytes apart holding the
    /// picture's `reach` (left, top, width and height, from a grid line of
    /// the block): each cell takes the rounded mean of each channel over its
    /// pixels in the reach, and its part inside the area is written.
    pub fn pixelate(&self, pixels: &mut [u8], pitch: usize, reach: [u32; 4]) {
        let (block, [reach_left, reach_top, reach_width, reach_height]) = (self.block, reach);
        let Some([left, top, width, height]) = overlap(self.area, reach) else {
            return;
        };
        if block == 0 || pixels.len() < pitch * reach_height as usize || pitch < reach_width as usize * 4 {
            return;
        }
        let (first_x, first_y) = ((left - reach_left) / block * block, (top - reach_top) / block * block);
        for cell_top in (first_y..top + height - reach_top).step_by(block as usize) {
            for cell_left in (first_x..left + width - reach_left).step_by(block as usize) {
                let (cell_right, cell_bottom) = ((cell_left + block).min(reach_width), (cell_top + block).min(reach_height));
                let mut sums = [0u64; 4];
                for row in cell_top..cell_bottom {
                    let start = row as usize * pitch + cell_left as usize * 4;
                    for pixel in pixels[start..start + (cell_right - cell_left) as usize * 4].chunks_exact(4) {
                        sums.iter_mut().zip(pixel).for_each(|(sum, channel)| *sum += u64::from(*channel));
                    }
                }
                let count = u64::from(cell_right - cell_left) * u64::from(cell_bottom - cell_top);
                let mean = sums.map(|sum| ((sum + count / 2) / count) as u8);
                let (from_x, to_x) = (cell_left.max(left - reach_left), cell_right.min(left + width - reach_left));
                for row in cell_top.max(top - reach_top)..cell_bottom.min(top + height - reach_top) {
                    let start = row as usize * pitch + from_x as usize * 4;
                    pixels[start..start + (to_x - from_x) as usize * 4].chunks_exact_mut(4).for_each(|pixel| pixel.copy_from_slice(&mean));
                }
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ExportMosaic, cell_reach, overlap};

    #[test]
    fn the_cells_read_run_from_grid_line_to_grid_line_held_to_the_picture() {
        assert_eq!(cell_reach([10, 5, 20, 10], 8, (100, 50)), Some([8, 0, 24, 16]));
        assert_eq!(cell_reach([90, 40, 50, 50], 8, (100, 50)), Some([88, 40, 12, 10]), "the far cells stop at the picture");
        assert_eq!(cell_reach([200, 0, 10, 10], 8, (100, 50)), None, "off the picture");
        assert_eq!(cell_reach([0, 0, 10, 10], 0, (100, 50)), None);
        assert_eq!(overlap([0, 0, 10, 10], [5, 5, 10, 10]), Some([5, 5, 5, 5]));
        assert_eq!(overlap([0, 0, 10, 10], [10, 0, 10, 10]), None, "edges that meet share nothing");
    }

    #[test]
    fn only_the_area_is_written_each_cell_with_the_mean_of_its_whole_self() {
        // A 16 x 8 reach from the picture's (8, 0), grey x + 10 y.
        let pitch = 16 * 4;
        let mut pixels: Vec<u8> = (0..8).flat_map(|y| (0..16).flat_map(move |x| [(x + 10 * y) as u8; 4])).collect();
        ExportMosaic { start: 0, end: 1, area: [10, 2, 12, 4], block: 8 }.pixelate(&mut pixels, pitch, [8, 0, 16, 8]);
        let at = |pixels: &[u8], x: usize, y: usize| pixels[y * pitch + x * 4];
        // The first cell, x 0..8, y 0..8: mean of x is 3.5, of 10 y 35, 38.5 rounds to 39.
        assert_eq!((at(&pixels, 2, 2), at(&pixels, 7, 5)), (39, 39));
        assert_eq!((at(&pixels, 8, 2), at(&pixels, 13, 5)), (47, 47), "the next cell, x 8..16");
        assert_eq!((at(&pixels, 1, 2), at(&pixels, 2, 1), at(&pixels, 14, 5), at(&pixels, 13, 6)), (21, 12, 64, 73), "outside the area: untouched");
    }
}
