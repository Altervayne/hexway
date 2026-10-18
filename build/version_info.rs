//! The version resource (`VS_VERSIONINFO`): the fixed numbers Explorer and
//! `GetFileVersionInfoW` read, then the words the file's Properties show, in
//! US English and UTF-16. Each block is its length, its value's length, its
//! kind (0 binary, 1 text), its key, then its value and its children, each on
//! a 4-byte boundary; a block's length counts its children but not the
//! padding after it.

// -- Crate Imports --
use super::resource_file::pad_to_four;

/// What one program's version resource says.
pub struct VersionWords<'a> {
    /// The four numbers of the version: major, minor, patch, build.
    pub numbers: [u16; 4],
    pub description: &'a str,
    pub internal_name: &'a str,
    pub file_name: &'a str,
}

/// The fixed part's signature, which also lets a reader find it in a program.
pub const FIXED_SIGNATURE: u32 = 0xFEEF_04BD;

/// The words every program says alike.
const COMPANY: &str = "Corridor Corporation";
const PRODUCT: &str = "Hexway";
const COPYRIGHT: &str = "Copyright (C) Corridor Corporation";

/// US English with the Unicode code page: `040904B0`, as the table's key
/// and the translation both name it.
const TABLE_KEY: &str = "040904B0";
const TRANSLATION: u32 = 0x04B0_0409;

/// The version numbers in `version` (`1.0.0`, a suffix after `-` or `+`
/// ignored), the fourth one zero.
pub fn version_numbers(version: &str) -> [u16; 4] {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let mut numbers = [0u16; 4];
    for (slot, part) in numbers.iter_mut().zip(core.split('.')) {
        *slot = part.parse().unwrap_or(0);
    }
    numbers
}

/// The version as its words write it: `1.0.0.0`.
fn dotted(numbers: [u16; 4]) -> String {
    numbers.map(|number| number.to_string()).join(".")
}

/// The resource's bytes.
pub fn version_resource(words: &VersionWords<'_>) -> Vec<u8> {
    let version = dotted(words.numbers);
    let strings = [
        ("CompanyName", COMPANY),
        ("FileDescription", words.description),
        ("FileVersion", version.as_str()),
        ("InternalName", words.internal_name),
        ("LegalCopyright", COPYRIGHT),
        ("OriginalFilename", words.file_name),
        ("ProductName", PRODUCT),
        ("ProductVersion", version.as_str()),
    ];
    let table: Vec<Vec<u8>> = strings.iter().map(|(key, value)| text_block(key, value)).collect();
    let string_file_info = block("StringFileInfo", 0, 1, &[], &[block(TABLE_KEY, 0, 1, &[], &table)]);
    let translation = block("Translation", 4, 0, &TRANSLATION.to_le_bytes(), &[]);
    let var_file_info = block("VarFileInfo", 0, 1, &[], &[translation]);
    let fixed = fixed_info(words.numbers);
    block("VS_VERSION_INFO", fixed.len() as u16, 0, &fixed, &[string_file_info, var_file_info])
}

/// `VS_FIXEDFILEINFO`: the version twice, for the file and the product, an
/// application for Windows NT, no flags, no date.
fn fixed_info(numbers: [u16; 4]) -> Vec<u8> {
    let high = (u32::from(numbers[0]) << 16) | u32::from(numbers[1]);
    let low = (u32::from(numbers[2]) << 16) | u32::from(numbers[3]);
    let fields: [u32; 13] = [
        FIXED_SIGNATURE,
        0x0001_0000,
        high,
        low,
        high,
        low,
        0x3F,
        0,
        // VOS_NT_WINDOWS32, VFT_APP.
        0x0004_0004,
        1,
        0,
        0,
        0,
    ];
    fields.iter().flat_map(|field| field.to_le_bytes()).collect()
}

/// A text block: `key` and its `value`, the value's length in UTF-16 units
/// with its null.
fn text_block(key: &str, value: &str) -> Vec<u8> {
    let units = utf16_with_null(value);
    let length = (units.len() / 2) as u16;
    block(key, length, 1, &units, &[])
}

/// One block with `value` and `children`.
fn block(key: &str, value_length: u16, kind: u16, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = vec![0, 0];
    bytes.extend_from_slice(&value_length.to_le_bytes());
    bytes.extend_from_slice(&kind.to_le_bytes());
    bytes.extend_from_slice(&utf16_with_null(key));
    pad_to_four(&mut bytes);
    bytes.extend_from_slice(value);
    for child in children {
        pad_to_four(&mut bytes);
        bytes.extend_from_slice(child);
    }
    let length = bytes.len() as u16;
    bytes[..2].copy_from_slice(&length.to_le_bytes());
    bytes
}

/// `text` as UTF-16 little-endian bytes, ending in a null unit.
fn utf16_with_null(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(|unit| unit.to_le_bytes()).collect()
}

/// The file version a program's version resource holds, found by the
/// resource's key and the fixed part's signature right after it: major,
/// minor, patch, build.
pub fn file_version_of(program: &[u8]) -> Option<[u16; 4]> {
    let key = utf16_with_null("VS_VERSION_INFO");
    let key_at = program.windows(key.len()).position(|window| window == key.as_slice())?;
    let signature = FIXED_SIGNATURE.to_le_bytes();
    let after_key = key_at + key.len();
    let near = program.get(after_key..after_key + 8)?;
    let at = after_key + near.windows(4).position(|window| window == signature)?;
    let field = |index: usize| {
        let start = at + index * 4;
        program.get(start..start + 4).map(|bytes| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    };
    let (high, low) = (field(2)?, field(3)?);
    Some([(high >> 16) as u16, high as u16, (low >> 16) as u16, low as u16])
}
