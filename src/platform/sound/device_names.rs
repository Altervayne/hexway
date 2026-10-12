//! What a device is called and what kind of output it is, read from its
//! property store: its friendly name ("Speakers (Realtek Audio)") and its
//! form factor (headphones and headsets draw as a headset). The two property
//! keys are defined here rather than enabling the device discovery bindings
//! for two constants.

// -- Windows Imports --
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::IMMDevice;
use windows::Win32::System::Com::STGM_READ;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Variant::{VT_LPWSTR, VT_UI4};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::core::GUID;

// -- Crate Imports --
use super::OutputKind;

/// `PKEY_Device_FriendlyName`.
pub(super) const FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

/// `PKEY_AudioEndpoint_FormFactor`.
const FORM_FACTOR: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x1da5d803_d492_4edd_8c23_e0c0ffee7f0e),
    pid: 0,
};

/// The form factors that draw as a headset: headphones and a headset.
const HEADPHONES: u32 = 3;
const HEADSET: u32 = 5;

/// The device's friendly name, empty when it has none, and its kind.
pub(super) fn describe(device: &IMMDevice) -> (String, OutputKind) {
    // SAFETY: reads this thread's device's property store; each variant is
    // read while it holds its value and cleared after.
    unsafe {
        let Ok(store) = device.OpenPropertyStore(STGM_READ) else {
            return (String::new(), OutputKind::Speakers);
        };
        let name = read_text(&store, &FRIENDLY_NAME).unwrap_or_default();
        let kind = match read_number(&store, &FORM_FACTOR) {
            Some(HEADPHONES | HEADSET) => OutputKind::Headset,
            _ => OutputKind::Speakers,
        };
        (name, kind)
    }
}

/// A text property.
///
/// # Safety
///
/// `store` belongs to this thread's apartment.
unsafe fn read_text(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<String> {
    // SAFETY: the caller's contract; the variant is cleared after its read.
    unsafe {
        let mut value: PROPVARIANT = store.GetValue(key).ok()?;
        let fields = &value.Anonymous.Anonymous;
        let text = (fields.vt == VT_LPWSTR && !fields.Anonymous.pwszVal.is_null())
            .then(|| fields.Anonymous.pwszVal.to_string().ok())
            .flatten();
        let _ = PropVariantClear(&mut value);
        text
    }
}

/// A whole-number property.
///
/// # Safety
///
/// `store` belongs to this thread's apartment.
unsafe fn read_number(store: &IPropertyStore, key: &PROPERTYKEY) -> Option<u32> {
    // SAFETY: the caller's contract; the variant is cleared after its read.
    unsafe {
        let mut value: PROPVARIANT = store.GetValue(key).ok()?;
        let fields = &value.Anonymous.Anonymous;
        let number = (fields.vt == VT_UI4).then_some(fields.Anonymous.ulVal);
        let _ = PropVariantClear(&mut value);
        number
    }
}
