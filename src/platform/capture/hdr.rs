//! Which screens are showing HDR. A screen in HDR mode composes in a wider
//! range than a grab can hold, so what a grab returns there is the standard-
//! range colour Windows composed. DXGI names each output's colour space; the
//! HDR one is the PQ transfer in BT.2020 primaries.

// -- Windows Imports --
use windows::Win32::Graphics::Dxgi::Common::{DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, DXGI_COLOR_SPACE_TYPE};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput6};
use windows::core::Interface;

// -- Crate Imports --
use super::super::monitor::ScreenRectangle;

/// Whether an output in `space` is showing HDR.
fn is_hdr(space: DXGI_COLOR_SPACE_TYPE) -> bool {
    space == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020
}

/// The desktop bounds of every attached screen that is showing HDR now; none
/// when DXGI cannot say.
pub fn hdr_screens() -> Vec<ScreenRectangle> {
    // SAFETY: a factory created and dropped here; every call below only reads
    // the adapters and outputs it lists.
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return Vec::new();
    };
    let mut screens = Vec::new();
    let mut adapter_index = 0;
    // SAFETY: an enumeration that ends with an error when the index runs out.
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(adapter_index) } {
        let mut output_index = 0;
        // SAFETY: as above, for the adapter's outputs.
        while let Ok(output) = unsafe { adapter.EnumOutputs(output_index) } {
            // SAFETY: reads the output's description.
            let described = output.cast::<IDXGIOutput6>().and_then(|output| unsafe { output.GetDesc1() });
            if let Ok(description) = described {
                if is_hdr(description.ColorSpace) && description.AttachedToDesktop.as_bool() {
                    let area = description.DesktopCoordinates;
                    screens.push(ScreenRectangle { left: area.left, top: area.top, right: area.right, bottom: area.bottom });
                }
            }
            output_index += 1;
        }
        adapter_index += 1;
    }
    screens
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::is_hdr;
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020,
        DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709,
    };

    #[test]
    fn only_the_pq_bt2020_space_is_hdr() {
        assert!(is_hdr(DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020));
        assert!(!is_hdr(DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709), "the standard desktop");
        assert!(!is_hdr(DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709), "linear scRGB is the swap chain's, not a screen's");
    }
}
