//! Custom tile images: `%APPDATA%\Hexway\images\<16 hex>.png`, each named by
//! the FNV-1a 64 hash of its own bytes, so the same picture is stored once. A
//! record names an image by that bare name only (`image:9f3c0a17e2b4d861.png`);
//! the grammar admits no separator, no `..`, no drive and no stream, so a
//! reference can only ever name a file directly inside the images folder. An
//! image file is created exclusively, so nothing that exists is ever
//! replaced; it must read back as written, and is never changed or deleted
//! afterwards.

// -- Std Imports --
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const IMAGES_FOLDER_NAME: &str = "images";
/// The most `-N` suffixes tried when names collide.
const MAXIMUM_SUFFIX: u32 = 999;

/// `%APPDATA%\Hexway\images`.
pub fn default_images_folder() -> Option<PathBuf> {
    Some(super::hexway_folder("APPDATA")?.join(IMAGES_FOLDER_NAME))
}

/// `[0-9a-f]{16}(-[0-9]{1,3})?.png`, nothing else.
pub fn is_image_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".png") else {
        return false;
    };
    let (hash, suffix) = match stem.split_once('-') {
        Some((hash, suffix)) => (hash, Some(suffix)),
        None => (stem, None),
    };
    let hash_valid = hash.len() == 16
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    let suffix_valid = suffix.is_none_or(|suffix| {
        (1..=3).contains(&suffix.len()) && suffix.bytes().all(|byte| byte.is_ascii_digit())
    });
    hash_valid && suffix_valid
}

/// The file a bare image name refers to in `folder`, or `None` when the name
/// is not one.
pub fn image_file(folder: &Path, name: &str) -> Option<PathBuf> {
    is_image_name(name).then(|| folder.join(name))
}

/// The content name of `bytes`: FNV-1a 64 as 16 lower-case hex. It only
/// tells pictures apart; a collision is caught by comparing bytes.
fn content_name(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// The bare name `bytes` are stored under when no other picture holds it.
pub fn image_name_of(bytes: &[u8]) -> String {
    format!("{}.png", content_name(bytes))
}

/// Store `bytes` (a finished PNG) in `folder` and return its bare name. A file
/// of that name with the same bytes is reused; one with other bytes (a
/// collision, or damage) is left alone and `-2`, `-3`... is tried. Nothing
/// that exists is ever overwritten.
pub fn store_image(folder: &Path, bytes: &[u8]) -> io::Result<String> {
    std::fs::create_dir_all(folder)?;
    let hash = content_name(bytes);
    for suffix in 1..=MAXIMUM_SUFFIX {
        let name = if suffix == 1 {
            format!("{hash}.png")
        } else {
            format!("{hash}-{suffix}.png")
        };
        let path = folder.join(&name);
        match std::fs::read(&path) {
            Ok(existing) if existing == bytes => return Ok(name),
            Ok(_) => continue,
            Err(error) if error.kind() == ErrorKind::NotFound => match write_once(&path, bytes) {
                Ok(()) => return Ok(name),
                // Another writer took the name first: reuse it if it holds
                // the same picture, else try the next name.
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                    if std::fs::read(&path)? == bytes {
                        return Ok(name);
                    }
                }
                Err(error) => return Err(error),
            },
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other("every name for this image is taken"))
}

/// Write `bytes` into a new file at `path`, which must not exist: the file
/// is created exclusively, so an image that appeared meanwhile is never
/// replaced, and it must read back as written or it is removed again.
fn write_once(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let checked = written.and_then(|()| {
        if std::fs::read(path)? == bytes {
            Ok(())
        } else {
            Err(io::Error::other("the image did not read back as written"))
        }
    });
    if checked.is_err() {
        let _ = std::fs::remove_file(path);
    }
    checked
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{content_name, image_file, is_image_name, store_image};
    use crate::config::scratch::ScratchDirectory;
    use std::path::Path;

    const NAME: &str = "9f3c0a17e2b4d861.png";

    #[test]
    fn a_bare_content_name_is_the_only_name() {
        assert!(is_image_name(NAME));
        assert!(is_image_name("9f3c0a17e2b4d861-2.png"));
        assert!(is_image_name("9f3c0a17e2b4d861-999.png"));
    }

    #[test]
    fn no_written_name_can_leave_the_images_folder() {
        let hostile = [
            "",
            ".png",
            "..",
            "../9f3c0a17e2b4d861.png",
            "..\\9f3c0a17e2b4d861.png",
            "..%2f9f3c0a17e2b4d861.png",
            "sub/9f3c0a17e2b4d861.png",
            "sub\\9f3c0a17e2b4d861.png",
            "/9f3c0a17e2b4d861.png",
            "\\9f3c0a17e2b4d861.png",
            "C:9f3c0a17e2b4d861.png",
            "C:\\Windows\\9f3c0a17e2b4d861.png",
            "\\\\server\\share\\9f3c0a17e2b4d861.png",
            "\\\\?\\C:\\9f3c0a17e2b4d861.png",
            "9f3c0a17e2b4d861.png:secret",
            "9f3c0a17e2b4d861.png::$DATA",
            "9f3c0a17e2b4d861.png ",
            " 9f3c0a17e2b4d861.png",
            "9f3c0a17e2b4d861.png.",
            "9f3c0a17e2b4d861.png\0",
            "9f3c0a17e2b4d861\0.png",
            "9F3C0A17E2B4D861.png",
            "9f3c0a17e2b4d861.PNG",
            "9f3c0a17e2b4d861.jpg",
            "9f3c0a17e2b4d861.png.png",
            "9f3c0a17e2b4d86.png",
            "9f3c0a17e2b4d8611.png",
            "9f3c0a17e2b4d861-.png",
            "9f3c0a17e2b4d861-1234.png",
            "9f3c0a17e2b4d861--2.png",
            "9f3c0a17e2b4d861-2-3.png",
            "9f3c0a17e2b4d861-x.png",
            "9f3c0a17e2b4d86\u{0661}.png",
            "9f3c0a17e2b4d86\u{FF11}.png",
            "con.png",
            "nul",
            "9f3c0a17e2b4d861/.png",
        ];
        for name in hostile {
            assert!(!is_image_name(name), "{name:?}");
            assert_eq!(image_file(Path::new("C:\\images"), name), None, "{name:?}");
        }
    }

    #[test]
    fn a_resolved_image_sits_directly_in_the_folder() {
        let folder = Path::new("C:\\Users\\x\\AppData\\Roaming\\Hexway\\images");
        let file = image_file(folder, NAME).expect("a bare name resolves");
        assert_eq!(file.parent(), Some(folder));
        assert_eq!(file.file_name().and_then(|name| name.to_str()), Some(NAME));
    }

    #[test]
    fn a_name_is_the_fnv_hash_of_the_bytes() {
        assert_eq!(content_name(b""), "cbf29ce484222325");
        assert_eq!(content_name(b"a"), "af63dc4c8601ec8c");
        assert_eq!(content_name(b"foobar"), "85944171f73967e8");
    }

    #[test]
    fn the_same_picture_is_stored_once_and_a_collision_takes_a_suffix() {
        let scratch = ScratchDirectory::new("images-write-once");
        let folder = scratch.path.join("images");
        let first = store_image(&folder, b"picture").unwrap();
        assert_eq!(first, format!("{}.png", content_name(b"picture")));
        assert_eq!(store_image(&folder, b"picture").unwrap(), first);
        // Another picture already holding the name is never overwritten.
        let taken = folder.join(format!("{}.png", content_name(b"second")));
        std::fs::write(&taken, b"something else").unwrap();
        let second = store_image(&folder, b"second").unwrap();
        assert_eq!(second, format!("{}-2.png", content_name(b"second")));
        assert_eq!(std::fs::read(&taken).unwrap(), b"something else");
        assert_eq!(std::fs::read(folder.join(&second)).unwrap(), b"second");
        let leftovers = std::fs::read_dir(&folder)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "tmp"))
            .count();
        assert_eq!(leftovers, 0);
    }
}
