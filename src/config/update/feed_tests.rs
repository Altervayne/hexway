//! `update.txt` written and read back, and each way it is refused.

// -- Crate Imports --
use super::{MOST_SETUP_BYTES, MOST_UPDATE_BYTES, SignedUpdate, UpdateNotice, UpdateRefused, signed_update};
use crate::config::update::UpdateVersion;

fn notice() -> UpdateNotice {
    UpdateNotice {
        serial: 12,
        version: UpdateVersion::parse("1.4.1").unwrap(),
        date: "2026-12-27".to_owned(),
        size: 4_194_304,
        sha256: std::array::from_fn(|index| index as u8),
        notes: "Fixed\n- One = two.\n\nNew\n- Caf\u{E9}.".to_owned(),
    }
}

fn read(body: &[u8]) -> Result<UpdateNotice, UpdateRefused> {
    let file = signed_update(&[7; 64], body);
    let split = SignedUpdate::split(&file)?;
    UpdateNotice::parse(split.verified(|_, _| true).expect("the check accepts"))
}

fn body() -> String {
    String::from_utf8(notice().body()).unwrap()
}

fn changed(from: &str, to: &str) -> Result<UpdateNotice, UpdateRefused> {
    let body = body();
    assert!(body.contains(from), "{from:?}");
    read(body.replacen(from, to, 1).as_bytes())
}

#[test]
fn a_written_file_reads_back_and_the_check_sees_the_exact_signed_bytes() {
    let body = notice().body();
    let signature: [u8; 64] = std::array::from_fn(|index| 200 - index as u8);
    let file = signed_update(&signature, &body);
    let verified = SignedUpdate::split(&file).unwrap().verified(|signed, given| {
        assert_eq!(signed, body.as_slice());
        assert_eq!(given, &signature);
        true
    });
    assert_eq!(UpdateNotice::parse(verified.unwrap()), Ok(notice()));
    assert!(SignedUpdate::split(&file).unwrap().verified(|_, _| false).is_none());
}

#[test]
fn windows_line_ends_read_and_an_unknown_key_is_passed_over() {
    assert_eq!(read(body().replace('\n', "\r\n").as_bytes()), Ok(notice()));
    assert_eq!(changed("size =", "channel = stable\nsize ="), Ok(notice()));
}

#[test]
fn the_body_has_the_published_shape() {
    let hash = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
    let expected = format!(
        "hexway-update 1\nserial = 12\nversion = 1.4.1\ndate = 2026-12-27\nsize = 4194304\nsha256 = {hash}\n\
         notes =\nFixed\n- One = two.\n\nNew\n- Caf\u{E9}.\n"
    );
    assert_eq!(body(), expected);
}

#[test]
fn a_file_without_a_signature_or_too_large_does_not_split() {
    let split = |file: &[u8]| SignedUpdate::split(file).map(|_| ());
    assert_eq!(split(b""), Err(UpdateRefused::NoSignature));
    assert_eq!(split(b"<html>\n"), Err(UpdateRefused::NoSignature));
    assert_eq!(split(b"Zm9v\nhexway-update 1\n"), Err(UpdateRefused::NoSignature));
    assert_eq!(split(&signed_update(&[1; 64], &[b'a'; MOST_UPDATE_BYTES])), Err(UpdateRefused::TooLarge));
}

#[test]
fn every_key_is_needed_once() {
    for key in ["serial", "version", "date", "size", "sha256", "notes"] {
        let line = body().lines().find(|line| line.starts_with(key)).unwrap().to_owned() + "\n";
        assert_eq!(changed(&line, ""), Err(if key == "notes" { UpdateRefused::BadLine } else { UpdateRefused::Missing(key) }));
        if key != "notes" {
            assert_eq!(changed(&line, &line.repeat(2)), Err(UpdateRefused::Doubled(key)));
        }
    }
    assert_eq!(read(b"hexway-update 1\n"), Err(UpdateRefused::Missing("notes")));
}

#[test]
fn a_wrong_word_value_or_character_is_refused() {
    assert_eq!(changed("hexway-update 1", "hexway-update 2"), Err(UpdateRefused::FirstLine));
    for (from, to, key) in [
        ("serial = 12", "serial = +12", "serial"),
        ("1.4.1", "1.4", "version"),
        ("2026-12-27", "2026-02-30", "date"),
        ("4194304", "0", "size"),
        ("sha256 = 00", "sha256 = 0g", "sha256"),
        ("sha256 = 00", "sha256 = ", "sha256"),
    ] {
        assert_eq!(changed(from, to), Err(UpdateRefused::Bad(key)), "{to}");
    }
    let over = (MOST_SETUP_BYTES + 1).to_string();
    assert_eq!(changed("4194304", &over), Err(UpdateRefused::Bad("size")));
    assert!(changed("4194304", &MOST_SETUP_BYTES.to_string()).is_ok());
    for bad in ["\u{0}", "\t", "\u{1b}", "\r."] {
        assert_eq!(changed("- One", &format!("- {bad}One")), Err(UpdateRefused::ControlCharacter), "{bad:?}");
    }
    assert_eq!(read(b"hexway-update 1\n\xff"), Err(UpdateRefused::NotText));
}
