//! The pictures a setup file carries. Each is taken only whole: base64 short
//! enough that it cannot decode past the picture cap, so a larger one is
//! never decoded at all, that decodes exactly, as many bytes as its record
//! says, and a PNG by its signature. It is named by its own content, as every
//! stored picture is, so one already in the images folder is reused, and the
//! records naming it are written with that name. A picture taken nowhere
//! else is written once, before the import's step, by whoever stores it;
//! each record naming one left behind is counted out where it is read.

// -- Crate Imports --
use super::PICTURE_CAP;
use super::base64::decode_base64;
use super::import::ImportPlan;
use super::import_records::Map;
use crate::config::images::image_name_of;
use crate::config::ini::IniDocument;

/// The eight bytes every PNG begins with.
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// Read every picture of the file into `plan`, naming each in `map` by the
/// file name its records give it.
pub(super) fn plan_pictures(document: &IniDocument, map: &mut Map, plan: &mut ImportPlan) {
    for section in document.sections() {
        let lower = section.name.to_ascii_lowercase();
        let Some(stem) = lower.strip_prefix("image.") else {
            continue;
        };
        let value = |key: &str| section.entry(key).map(|entry| entry.value.trim());
        let declared = value("bytes").and_then(|bytes| bytes.parse::<usize>().ok());
        let decoded = value("data")
            .filter(|data| data.len() <= PICTURE_CAP / 3 * 4)
            .and_then(decode_base64);
        let whole = decoded
            .filter(|bytes| Some(bytes.len()) == declared && bytes.starts_with(&PNG_SIGNATURE));
        let Some(bytes) = whole else {
            continue;
        };
        let name = image_name_of(&bytes);
        map.pictures.insert(format!("{stem}.png"), name.clone());
        if !plan.pictures.iter().any(|(held, _)| *held == name) {
            plan.pictures.push((name, bytes));
        }
    }
}
